use chrono::Utc;
use serde::{Deserialize, Serialize};
use socialdl_core::config::{AppConfig, AppDirectories};
use socialdl_core::error::SocialDlError;
use socialdl_core::models::{
    BridgeEvent, BulkDownloadRequest, CreateDownloadRequest, DownloadTask, HistoryRecord,
    TaskProgress, TaskState,
};
use socialdl_core::platforms::PlatformRegistry;
use socialdl_core::storage::Storage;
use socialdl_engines::EngineRouter;
use socialdl_engines::traits::EngineDownloadContext;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Notify, RwLock, watch};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BulkSubmitSummary {
    pub accepted: Vec<DownloadTask>,
    pub skipped_duplicates: Vec<String>,
    pub rejected: Vec<BulkRejectedItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BulkRejectedItem {
    pub url: String,
    pub reason: String,
}

pub struct QueueManager {
    dirs: AppDirectories,
    config: Arc<RwLock<AppConfig>>,
    storage: Arc<Storage>,
    router: Arc<EngineRouter>,
    tasks: RwLock<HashMap<Uuid, DownloadTask>>,
    cancel_senders: RwLock<HashMap<Uuid, watch::Sender<bool>>>,
    paused: RwLock<bool>,
    submit_lock: tokio::sync::Mutex<()>,
    scheduler_notify: Notify,
    event_tx: tokio::sync::broadcast::Sender<BridgeEvent>,
}

impl QueueManager {
    pub fn new(
        dirs: AppDirectories,
        config: Arc<RwLock<AppConfig>>,
        storage: Arc<Storage>,
        router: Arc<EngineRouter>,
        event_tx: tokio::sync::broadcast::Sender<BridgeEvent>,
    ) -> Result<Arc<Self>, SocialDlError> {
        // Recover interrupted tasks from previous abrupt shutdown and clean orphaned temp dirs
        let _ = storage.recover_interrupted_tasks();
        cleanup_orphaned_staging_dirs(&dirs.temp_dir);

        let initial_tasks = storage.load_all_tasks()?;
        let mut map = HashMap::with_capacity(initial_tasks.len());
        for t in initial_tasks {
            map.insert(t.id, t);
        }

        let manager = Arc::new(Self {
            dirs,
            config,
            storage,
            router,
            tasks: RwLock::new(map),
            cancel_senders: RwLock::new(HashMap::new()),
            paused: RwLock::new(false),
            submit_lock: tokio::sync::Mutex::new(()),
            scheduler_notify: Notify::new(),
            event_tx,
        });

        let worker_ref = Arc::clone(&manager);
        tokio::spawn(async move {
            worker_ref.scheduler_loop().await;
        });

        manager.scheduler_notify.notify_one();
        Ok(manager)
    }

    pub fn subscribe_events(&self) -> tokio::sync::broadcast::Receiver<BridgeEvent> {
        self.event_tx.subscribe()
    }

    pub fn emit_event(&self, evt: BridgeEvent) {
        let _ = self.event_tx.send(evt);
    }

    pub async fn is_paused(&self) -> bool {
        *self.paused.read().await
    }

    pub async fn counts(&self) -> (usize, usize) {
        let tasks = self.tasks.read().await;
        let active = tasks.values().filter(|t| t.state.is_active()).count();
        let queued = tasks
            .values()
            .filter(|t| t.state == TaskState::Queued || t.state == TaskState::Retrying)
            .count();
        (active, queued)
    }

    pub async fn list_tasks(&self) -> Vec<DownloadTask> {
        let tasks = self.tasks.read().await;
        let mut list: Vec<DownloadTask> = tasks.values().cloned().collect();
        list.sort_by(|a, b| {
            b.priority
                .cmp(&a.priority)
                .then_with(|| b.created_at.cmp(&a.created_at))
        });
        list
    }

    pub async fn get_task(&self, id: &Uuid) -> Result<DownloadTask, SocialDlError> {
        let tasks = self.tasks.read().await;
        tasks
            .get(id)
            .cloned()
            .ok_or_else(|| SocialDlError::TaskNotFound(id.to_string()))
    }

    pub async fn submit_download(
        &self,
        req: CreateDownloadRequest,
    ) -> Result<DownloadTask, SocialDlError> {
        let validated = PlatformRegistry::validate_url(&req.url)?;
        let cfg = self.config.read().await.clone();

        // Serialize submission so concurrent tabs cannot both pass the duplicate check.
        let _submission = self.submit_lock.lock().await;
        // Duplicate prevention check (active queue + verified existing history files)
        if cfg.queue.prevent_duplicates && !req.allow_duplicate {
            {
                let tasks = self.tasks.read().await;
                if let Some(existing) = tasks.values().find(|t| {
                    t.canonical_url == validated.canonical
                        && t.preferences == req.preferences
                        && t.fallback_media_url == req.fallback_media_url
                        && (matches!(t.state, TaskState::Queued | TaskState::Retrying)
                            || t.state.is_active()
                            || (t.state == TaskState::Completed
                                && !t.output_files.is_empty()
                                && t.output_files
                                    .iter()
                                    .all(|p| std::path::Path::new(p).exists())))
                }) {
                    return Err(SocialDlError::Validation(format!(
                        "Duplicate download prevented: '{}' is already queued or downloaded (pass allow_duplicate=true to download again).",
                        existing.title.as_deref().unwrap_or(&existing.canonical_url)
                    )));
                }
            }
            // Legacy history has no preferences; only default downloads can use this fallback.
            if req.preferences == socialdl_core::models::DownloadPreferences::default()
                && req.fallback_media_url.is_none()
                && let Ok(Some(hist)) = self
                    .storage
                    .find_existing_history_for_url(&validated.canonical)
                && hist.mode == req.preferences.mode
            {
                return Err(SocialDlError::Validation(format!(
                    "Duplicate download prevented: '{}' already exists in your downloads folder.",
                    hist.title
                )));
            }
        }

        // Merge platform-specific override defaults when user uses Auto defaults
        let now = Utc::now();
        let preferred_engine = self
            .router
            .select_engine_order(&validated, req.preferences.mode, &cfg)
            .await
            .into_iter()
            .next()
            .unwrap_or(validated.platform.preferred_engine);

        let task = DownloadTask {
            id: Uuid::new_v4(),
            source_url: req.url,
            canonical_url: validated.canonical,
            platform_id: validated.platform.id.to_string(),
            platform_name: validated.platform.name.to_string(),
            title: req.title_hint,
            author: req.author_hint,
            thumbnail_url: None,
            engine: preferred_engine,
            preferences: req.preferences,
            state: TaskState::Queued,
            priority: req.priority.clamp(-100, 100),
            retry_count: 0,
            max_retries: cfg.queue.max_retries,
            progress: TaskProgress::default(),
            output_files: Vec::new(),
            output_dir: None,
            resolved_direct_url: None,
            fallback_media_url: req.fallback_media_url,
            probe_summary: None,
            error: None,
            can_resume: true,
            created_at: now,
            updated_at: now,
            completed_at: None,
        };

        self.storage.upsert_task(&task)?;
        {
            let mut tasks = self.tasks.write().await;
            tasks.insert(task.id, task.clone());
        }

        self.emit_event(BridgeEvent::TaskUpdated(Box::new(task.clone())));
        self.broadcast_queue_state().await;
        self.scheduler_notify.notify_one();

        Ok(task)
    }

    pub async fn submit_bulk(
        &self,
        bulk: BulkDownloadRequest,
    ) -> Result<BulkSubmitSummary, SocialDlError> {
        if bulk.items.is_empty() {
            return Err(SocialDlError::Validation(
                "Bulk download list is empty".into(),
            ));
        }
        if bulk.items.len() > 250 {
            return Err(SocialDlError::Validation(
                "Bulk batch size is capped at 250 URLs per submission to respect platform limits"
                    .into(),
            ));
        }

        let mut seen_canonical = HashSet::new();
        let mut accepted = Vec::new();
        let mut skipped_duplicates = Vec::new();
        let mut rejected = Vec::new();

        for item in bulk.items {
            let trimmed = item.url.trim();
            if trimmed.is_empty() {
                continue;
            }

            let validated = match PlatformRegistry::validate_url(trimmed) {
                Ok(v) => v,
                Err(e) => {
                    rejected.push(BulkRejectedItem {
                        url: trimmed.to_string(),
                        reason: e.to_string(),
                    });
                    continue;
                }
            };

            if !seen_canonical.insert(validated.canonical.clone()) {
                skipped_duplicates.push(trimmed.to_string());
                continue;
            }

            let prefs = item
                .preferences
                .unwrap_or_else(|| bulk.global_preferences.clone());

            match self
                .submit_download(CreateDownloadRequest {
                    url: trimmed.to_string(),
                    preferences: prefs,
                    priority: 0,
                    allow_duplicate: !bulk.skip_duplicates,
                    title_hint: None,
                    author_hint: None,
                    fallback_media_url: None,
                })
                .await
            {
                Ok(task) => accepted.push(task),
                Err(SocialDlError::Validation(msg)) if msg.contains("Duplicate") => {
                    skipped_duplicates.push(trimmed.to_string());
                }
                Err(e) => rejected.push(BulkRejectedItem {
                    url: trimmed.to_string(),
                    reason: e.to_string(),
                }),
            }
        }

        Ok(BulkSubmitSummary {
            accepted,
            skipped_duplicates,
            rejected,
        })
    }

    pub async fn pause_queue(&self) {
        *self.paused.write().await = true;
        self.broadcast_queue_state().await;
    }

    pub async fn resume_queue(&self) {
        *self.paused.write().await = false;
        self.broadcast_queue_state().await;
        self.scheduler_notify.notify_one();
    }

    pub async fn cancel_task(&self, id: &Uuid) -> Result<DownloadTask, SocialDlError> {
        let mut tasks = self.tasks.write().await;
        let task = tasks
            .get_mut(id)
            .ok_or_else(|| SocialDlError::TaskNotFound(id.to_string()))?;

        if !task.state.is_terminal() {
            task.state = TaskState::Cancelled;
            task.progress.stage_label = "Cancelled".into();
            task.updated_at = Utc::now();
            self.storage.upsert_task(task)?;
        }
        let snapshot = task.clone();
        if let Some(tx) = self.cancel_senders.read().await.get(id) {
            let _ = tx.send(true);
        }
        drop(tasks);

        self.emit_event(BridgeEvent::TaskUpdated(Box::new(snapshot.clone())));
        self.broadcast_queue_state().await;
        self.scheduler_notify.notify_one();
        Ok(snapshot)
    }

    pub async fn cancel_all(&self) -> Result<usize, SocialDlError> {
        let ids: Vec<Uuid> = {
            let tasks = self.tasks.read().await;
            tasks
                .values()
                .filter(|t| !t.state.is_terminal())
                .map(|t| t.id)
                .collect()
        };
        let count = ids.len();
        for id in ids {
            let _ = self.cancel_task(&id).await;
        }
        Ok(count)
    }

    pub async fn retry_task(&self, id: &Uuid) -> Result<DownloadTask, SocialDlError> {
        let mut tasks = self.tasks.write().await;
        let task = tasks
            .get_mut(id)
            .ok_or_else(|| SocialDlError::TaskNotFound(id.to_string()))?;

        if task.state.is_active() || self.cancel_senders.read().await.contains_key(id) {
            return Err(SocialDlError::Validation(
                "Task is currently active and cannot be retried".into(),
            ));
        }

        task.state = TaskState::Queued;
        task.retry_count = 0;
        task.error = None;
        task.progress = TaskProgress::default();
        task.updated_at = Utc::now();
        self.storage.upsert_task(task)?;

        let snapshot = task.clone();
        drop(tasks);

        self.emit_event(BridgeEvent::TaskUpdated(Box::new(snapshot.clone())));
        self.broadcast_queue_state().await;
        self.scheduler_notify.notify_one();
        Ok(snapshot)
    }

    pub async fn retry_failed(&self) -> Result<usize, SocialDlError> {
        let ids: Vec<Uuid> = {
            let tasks = self.tasks.read().await;
            tasks
                .values()
                .filter(|t| matches!(t.state, TaskState::Failed | TaskState::Interrupted))
                .map(|t| t.id)
                .collect()
        };
        let mut count = 0;
        for id in ids {
            if self.retry_task(&id).await.is_ok() {
                count += 1;
            }
        }
        Ok(count)
    }

    pub async fn set_priority(
        &self,
        id: &Uuid,
        priority: i32,
    ) -> Result<DownloadTask, SocialDlError> {
        let mut tasks = self.tasks.write().await;
        let task = tasks
            .get_mut(id)
            .ok_or_else(|| SocialDlError::TaskNotFound(id.to_string()))?;
        task.priority = priority.clamp(-100, 100);
        task.updated_at = Utc::now();
        self.storage.upsert_task(task)?;
        let snapshot = task.clone();
        drop(tasks);

        self.emit_event(BridgeEvent::TaskUpdated(Box::new(snapshot.clone())));
        Ok(snapshot)
    }

    pub async fn remove_task(&self, id: &Uuid) -> Result<bool, SocialDlError> {
        let _ = self.cancel_task(id).await;
        let removed_mem = self.tasks.write().await.remove(id).is_some();
        let removed_db = self.storage.delete_task(id)?;
        self.broadcast_queue_state().await;
        Ok(removed_mem || removed_db)
    }

    pub async fn clear_completed(&self) -> Result<usize, SocialDlError> {
        let cleared = self.storage.clear_completed_only_tasks()?;
        let mut tasks = self.tasks.write().await;
        tasks.retain(|_, t| t.state != TaskState::Completed);
        drop(tasks);
        self.broadcast_queue_state().await;
        Ok(cleared)
    }

    pub async fn clear_failed(&self) -> Result<usize, SocialDlError> {
        let cleared = self.storage.clear_failed_tasks()?;
        let mut tasks = self.tasks.write().await;
        tasks.retain(|_, t| {
            !matches!(
                t.state,
                TaskState::Failed | TaskState::Cancelled | TaskState::Interrupted
            )
        });
        drop(tasks);
        self.broadcast_queue_state().await;
        Ok(cleared)
    }

    async fn broadcast_queue_state(&self) {
        let paused = self.is_paused().await;
        let (active_count, queued_count) = self.counts().await;
        self.emit_event(BridgeEvent::QueueStateChanged {
            paused,
            queued_count,
            active_count,
        });
    }

    async fn scheduler_loop(self: Arc<Self>) {
        loop {
            self.scheduler_notify.notified().await;

            loop {
                if self.is_paused().await {
                    break;
                }

                let max_conc = self.config.read().await.queue.max_concurrent_downloads;
                let next_task_id = {
                    let mut tasks = self.tasks.write().await;
                    let active_count = tasks.values().filter(|t| t.state.is_active()).count();
                    if active_count >= max_conc {
                        None
                    } else {
                        let candidate = tasks
                            .values()
                            .filter(|t| t.state == TaskState::Queued)
                            .max_by(|a, b| {
                                a.priority
                                    .cmp(&b.priority)
                                    .then_with(|| b.created_at.cmp(&a.created_at))
                            })
                            .map(|t| t.id);

                        if let Some(id) = candidate
                            && let Some(t) = tasks.get_mut(&id)
                        {
                            t.state = TaskState::Preparing;
                            t.updated_at = Utc::now();
                            let _ = self.storage.upsert_task(t);
                        }
                        candidate
                    }
                };

                let Some(task_id) = next_task_id else {
                    break;
                };

                let mgr = Arc::clone(&self);
                tokio::spawn(async move {
                    mgr.execute_single_task(task_id).await;
                });
            }
        }
    }

    async fn execute_single_task(self: Arc<Self>, task_id: Uuid) {
        let (cancel_tx, cancel_rx) = watch::channel(false);
        let task_snapshot = {
            let tasks = self.tasks.read().await;
            let Some(t) = tasks.get(&task_id).cloned() else {
                return;
            };
            if t.state != TaskState::Preparing {
                return;
            }
            self.cancel_senders.write().await.insert(task_id, cancel_tx);
            t
        };

        let validated = match PlatformRegistry::validate_url(&task_snapshot.source_url) {
            Ok(v) => v,
            Err(err) => {
                self.mark_task_failed(task_id, err, false).await;
                self.cancel_senders.write().await.remove(&task_id);
                self.scheduler_notify.notify_one();
                return;
            }
        };

        let cfg = self.config.read().await.clone();

        let staging_dir = self.dirs.temp_dir.join(format!("task-{task_id}"));
        let subdir_template = task_snapshot
            .preferences
            .custom_subdirectory
            .clone()
            .unwrap_or_else(|| {
                cfg.paths
                    .organization
                    .subdir_template(&cfg.paths.custom_subdir_template)
            });

        let mgr_for_cb = Arc::clone(&self);
        let on_progress: socialdl_engines::traits::ProgressCallback =
            Arc::new(move |new_state, prog| {
                let mgr_inner = Arc::clone(&mgr_for_cb);
                tokio::spawn(async move {
                    mgr_inner
                        .update_live_progress(task_id, new_state, prog)
                        .await;
                });
            });

        let dl_ctx = EngineDownloadContext {
            task_id: task_id.to_string(),
            url: validated,
            preferences: task_snapshot.preferences.clone(),
            fallback_media_url: task_snapshot.fallback_media_url.clone(),
            title_hint: task_snapshot.title.clone(),
            author_hint: task_snapshot.author.clone(),
            staging_dir: staging_dir.clone(),
            final_base_dir: cfg.paths.download_dir.clone(),
            subdir_template,
            filename_template: cfg.paths.filename_template.clone(),
            timeout_seconds: cfg.queue.task_timeout_seconds,
            cancel_rx,
            on_progress,
        };

        let result = self.router.download(dl_ctx, &cfg).await;
        let _ = tokio::fs::remove_dir_all(&staging_dir).await;

        match result {
            Ok(done) => {
                let now = Utc::now();
                let files_str: Vec<String> = done
                    .output_files
                    .iter()
                    .map(|p| p.to_string_lossy().to_string())
                    .collect();
                let out_dir = done
                    .output_files
                    .first()
                    .and_then(|p| p.parent())
                    .map(|p| p.to_string_lossy().to_string());
                let total_size: u64 = done
                    .output_files
                    .iter()
                    .filter_map(|p| std::fs::metadata(p).ok().map(|m| m.len()))
                    .sum();

                let completed_snapshot = {
                    let mut tasks = self.tasks.write().await;
                    if let Some(t) = tasks.get_mut(&task_id) {
                        if t.state == TaskState::Cancelled {
                            drop(tasks);
                            self.cancel_senders.write().await.remove(&task_id);
                            self.broadcast_queue_state().await;
                            self.scheduler_notify.notify_one();
                            return;
                        }
                        t.state = TaskState::Completed;
                        t.engine = done.engine_used;
                        if done.title.is_some() {
                            t.title = done.title.clone();
                        }
                        if done.author.is_some() {
                            t.author = done.author.clone();
                        }
                        if done.thumbnail_url.is_some() {
                            t.thumbnail_url = done.thumbnail_url;
                        }
                        t.resolved_direct_url = done.resolved_direct_url;
                        t.output_files = files_str.clone();
                        t.output_dir = out_dir;
                        t.probe_summary = done.probe_summary;
                        t.error = None;
                        t.progress.percent = 100.0;
                        t.progress.downloaded_bytes = total_size;
                        t.progress.total_bytes = Some(total_size);
                        t.progress.stage_label = "Completed".into();
                        t.updated_at = now;
                        t.completed_at = Some(now);
                        let _ = self.storage.upsert_task(t);
                        Some(t.clone())
                    } else {
                        None
                    }
                };

                if let Some(snap) = completed_snapshot {
                    if !cfg.ui.private_mode {
                        let _ = self.storage.record_history(&HistoryRecord {
                            id: Uuid::new_v4(),
                            task_id: snap.id,
                            canonical_url: snap.canonical_url.clone(),
                            platform_id: snap.platform_id.clone(),
                            title: snap
                                .title
                                .clone()
                                .unwrap_or_else(|| snap.canonical_url.clone()),
                            author: snap.author.clone(),
                            mode: snap.preferences.mode,
                            output_files: files_str,
                            filesize_bytes: total_size,
                            engine: snap.engine,
                            completed_at: now,
                        });
                    }
                    self.emit_event(BridgeEvent::TaskUpdated(Box::new(snap)));
                }
            }
            Err(err) => {
                // Check if user cancelled
                let was_cancelled = {
                    let tasks = self.tasks.read().await;
                    tasks
                        .get(&task_id)
                        .map(|t| t.state == TaskState::Cancelled)
                        .unwrap_or(false)
                };
                if !was_cancelled {
                    let explanation = err.explain();
                    self.mark_task_failed(task_id, err, explanation.retry_recommended)
                        .await;
                }
            }
        }

        self.cancel_senders.write().await.remove(&task_id);
        self.broadcast_queue_state().await;
        self.scheduler_notify.notify_one();
    }

    async fn update_live_progress(&self, id: Uuid, new_state: TaskState, prog: TaskProgress) {
        let mut tasks = self.tasks.write().await;
        let Some(t) = tasks.get_mut(&id) else {
            return;
        };
        if t.state.is_terminal() {
            return;
        }
        t.state = new_state;
        t.progress = prog;
        t.updated_at = Utc::now();
        let snap = t.clone();
        drop(tasks);
        self.emit_event(BridgeEvent::TaskUpdated(Box::new(snap)));
    }

    async fn mark_task_failed(&self, id: Uuid, err: SocialDlError, can_auto_retry: bool) {
        let explanation = err.explain();
        let mut tasks = self.tasks.write().await;
        if let Some(t) = tasks.get_mut(&id) {
            if t.state == TaskState::Cancelled {
                return;
            }
            if can_auto_retry && t.retry_count < t.max_retries {
                t.retry_count += 1;
                t.state = TaskState::Retrying;
                let backoff_secs = 2u64.saturating_pow(t.retry_count).min(30);
                t.progress.stage_label = format!(
                    "Retrying automatically ({}/{}) in {}s",
                    t.retry_count, t.max_retries, backoff_secs
                );
                t.error = Some(explanation);
                t.updated_at = Utc::now();
                let _ = self.storage.upsert_task(t);
                self.emit_event(BridgeEvent::TaskUpdated(Box::new(t.clone())));
            } else {
                t.state = TaskState::Failed;
                t.progress.stage_label = "Failed".into();
                t.error = Some(explanation);
                t.updated_at = Utc::now();
                let _ = self.storage.upsert_task(t);
                self.emit_event(BridgeEvent::TaskUpdated(Box::new(t.clone())));
            }
        }
    }
}

impl QueueManager {
    /// Transitions tasks waiting in `Retrying` state back to `Queued` after backoff.
    pub fn start_retry_watchdog(self: &Arc<Self>) {
        let mgr = Arc::clone(self);
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(3));
            loop {
                interval.tick().await;
                let now = Utc::now();
                let mut woke = false;
                {
                    let mut tasks = mgr.tasks.write().await;
                    for t in tasks.values_mut() {
                        if t.state == TaskState::Retrying {
                            let wait = 2i64.saturating_pow(t.retry_count).min(30);
                            if (now - t.updated_at).num_seconds() >= wait {
                                t.state = TaskState::Queued;
                                t.updated_at = now;
                                let _ = mgr.storage.upsert_task(t);
                                mgr.emit_event(BridgeEvent::TaskUpdated(Box::new(t.clone())));
                                woke = true;
                            }
                        }
                    }
                }
                if woke {
                    mgr.scheduler_notify.notify_one();
                }
            }
        });
    }
}

fn cleanup_orphaned_staging_dirs(temp_dir: &std::path::Path) {
    if let Ok(entries) = std::fs::read_dir(temp_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.starts_with("task-"))
                    .unwrap_or(false)
            {
                let _ = std::fs::remove_dir_all(&p);
            }
        }
    }
}
