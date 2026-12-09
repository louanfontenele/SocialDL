use crate::error::SocialDlError;
use crate::models::{DownloadMode, DownloadTask, EngineKind, HistoryRecord, TaskState};
use crate::security::{constant_time_eq, generate_api_token, generate_pairing_code, sha256_hex};
use chrono::{DateTime, Duration, Utc};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Mutex;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairedClientRecord {
    pub id: String,
    pub client_name: String,
    pub browser_hint: Option<String>,
    pub created_at: DateTime<Utc>,
    pub last_used_at: DateTime<Utc>,
    pub revoked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingPairingCode {
    pub code: String,
    pub expires_at: DateTime<Utc>,
}

pub struct Storage {
    conn: Mutex<Connection>,
}

impl Storage {
    pub fn open(db_path: &Path) -> Result<Self, SocialDlError> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(db_path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;

        let storage = Self {
            conn: Mutex::new(conn),
        };
        storage.run_migrations()?;
        Ok(storage)
    }

    pub fn open_in_memory() -> Result<Self, SocialDlError> {
        let conn = Connection::open_in_memory()?;
        let storage = Self {
            conn: Mutex::new(conn),
        };
        storage.run_migrations()?;
        Ok(storage)
    }

    fn run_migrations(&self) -> Result<(), SocialDlError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| SocialDlError::Storage("Storage mutex poisoned".into()))?;

        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS schema_migrations (
                version INTEGER PRIMARY KEY,
                applied_at TEXT NOT NULL
            );
            ",
        )?;

        let current_version: i64 = conn
            .query_row(
                "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
                [],
                |row| row.get(0),
            )
            .unwrap_or(0);

        if current_version < 1 {
            conn.execute_batch(
                "
                CREATE TABLE IF NOT EXISTS pairing_codes (
                    code_hash TEXT PRIMARY KEY,
                    expires_at TEXT NOT NULL,
                    redeemed INTEGER NOT NULL DEFAULT 0,
                    created_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS paired_clients (
                    id TEXT PRIMARY KEY,
                    client_name TEXT NOT NULL,
                    browser_hint TEXT,
                    token_hash TEXT NOT NULL UNIQUE,
                    created_at TEXT NOT NULL,
                    last_used_at TEXT NOT NULL,
                    revoked INTEGER NOT NULL DEFAULT 0
                );

                CREATE TABLE IF NOT EXISTS tasks (
                    id TEXT PRIMARY KEY,
                    canonical_url TEXT NOT NULL,
                    platform_id TEXT NOT NULL,
                    state TEXT NOT NULL,
                    priority INTEGER NOT NULL DEFAULT 0,
                    payload_json TEXT NOT NULL,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                );

                CREATE INDEX IF NOT EXISTS idx_tasks_state ON tasks(state);
                CREATE INDEX IF NOT EXISTS idx_tasks_canonical ON tasks(canonical_url);

                CREATE TABLE IF NOT EXISTS history (
                    id TEXT PRIMARY KEY,
                    task_id TEXT NOT NULL,
                    canonical_url TEXT NOT NULL,
                    platform_id TEXT NOT NULL,
                    title TEXT NOT NULL,
                    author TEXT,
                    mode TEXT NOT NULL,
                    output_files_json TEXT NOT NULL,
                    filesize_bytes INTEGER NOT NULL,
                    engine TEXT NOT NULL,
                    completed_at TEXT NOT NULL
                );

                CREATE INDEX IF NOT EXISTS idx_history_canonical ON history(canonical_url);
                CREATE INDEX IF NOT EXISTS idx_history_completed ON history(completed_at DESC);
                ",
            )?;

            conn.execute(
                "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
                params![1i64, Utc::now().to_rfc3339()],
            )?;
        }

        Ok(())
    }

    /// Generates and persists a single-use short-lived pairing code (TTL = 5 minutes).
    pub fn issue_pairing_code(
        &self,
        ttl_seconds: i64,
    ) -> Result<PendingPairingCode, SocialDlError> {
        let code = generate_pairing_code();
        let normalized = normalize_pairing_code(&code);
        let code_hash = sha256_hex(&normalized);
        let now = Utc::now();
        let expires_at = now + Duration::seconds(ttl_seconds.clamp(30, 1800));

        let conn = self
            .conn
            .lock()
            .map_err(|_| SocialDlError::Storage("Storage mutex poisoned".into()))?;

        // Prune expired codes first
        conn.execute(
            "DELETE FROM pairing_codes WHERE expires_at < ?1 OR redeemed = 1",
            params![now.to_rfc3339()],
        )?;

        conn.execute(
            "INSERT INTO pairing_codes (code_hash, expires_at, redeemed, created_at) VALUES (?1, ?2, 0, ?3)",
            params![code_hash, expires_at.to_rfc3339(), now.to_rfc3339()],
        )?;

        Ok(PendingPairingCode { code, expires_at })
    }

    /// Redeems a pairing code once and issues a new 256-bit bearer token.
    pub fn redeem_pairing_code(
        &self,
        submitted_code: &str,
        client_name: &str,
        browser_hint: Option<&str>,
    ) -> Result<(String, PairedClientRecord), SocialDlError> {
        let normalized = normalize_pairing_code(submitted_code);
        if normalized.len() != 8 {
            return Err(SocialDlError::InvalidPairingCode);
        }
        let submitted_hash = sha256_hex(&normalized);
        let now = Utc::now();

        let conn = self
            .conn
            .lock()
            .map_err(|_| SocialDlError::Storage("Storage mutex poisoned".into()))?;

        let row: Option<(String, String, i64)> = conn
            .query_row(
                "SELECT code_hash, expires_at, redeemed FROM pairing_codes WHERE code_hash = ?1",
                params![submitted_hash],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;

        let Some((stored_hash, expires_str, redeemed)) = row else {
            return Err(SocialDlError::InvalidPairingCode);
        };

        if redeemed != 0 || !constant_time_eq(&stored_hash, &submitted_hash) {
            return Err(SocialDlError::InvalidPairingCode);
        }

        let expires_at = DateTime::parse_from_rfc3339(&expires_str)
            .map(|dt| dt.with_timezone(&Utc))
            .map_err(|_| SocialDlError::InvalidPairingCode)?;

        if now > expires_at {
            conn.execute(
                "DELETE FROM pairing_codes WHERE code_hash = ?1",
                params![stored_hash],
            )?;
            return Err(SocialDlError::InvalidPairingCode);
        }

        conn.execute(
            "UPDATE pairing_codes SET redeemed = 1 WHERE code_hash = ?1",
            params![stored_hash],
        )?;

        let raw_token = generate_api_token();
        let token_hash = sha256_hex(&raw_token);
        let client_id = Uuid::new_v4().to_string();
        let safe_name = client_name.trim();
        let final_name = if safe_name.is_empty() {
            "SocialDL Userscript"
        } else {
            safe_name
        };

        conn.execute(
            "INSERT INTO paired_clients (id, client_name, browser_hint, token_hash, created_at, last_used_at, revoked)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0)",
            params![
                client_id,
                final_name,
                browser_hint,
                token_hash,
                now.to_rfc3339(),
                now.to_rfc3339()
            ],
        )?;

        Ok((
            raw_token,
            PairedClientRecord {
                id: client_id,
                client_name: final_name.to_string(),
                browser_hint: browser_hint.map(|s| s.to_string()),
                created_at: now,
                last_used_at: now,
                revoked: false,
            },
        ))
    }

    /// Validates a bearer token and updates its `last_used_at` timestamp.
    pub fn validate_api_token(&self, raw_token: &str) -> Result<PairedClientRecord, SocialDlError> {
        let trimmed = raw_token.trim();
        if !trimmed.starts_with("sdl_") || trimmed.len() != 68 {
            return Err(SocialDlError::Unauthorized);
        }
        let hash = sha256_hex(trimmed);
        let conn = self
            .conn
            .lock()
            .map_err(|_| SocialDlError::Storage("Storage mutex poisoned".into()))?;

        let row = conn
            .query_row(
                "SELECT id, client_name, browser_hint, created_at, revoked FROM paired_clients WHERE token_hash = ?1",
                params![hash],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, Option<String>>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, i64>(4)?,
                    ))
                },
            )
            .optional()?;

        let Some((id, client_name, browser_hint, created_str, revoked)) = row else {
            return Err(SocialDlError::Unauthorized);
        };

        if revoked != 0 {
            return Err(SocialDlError::Unauthorized);
        }

        let now = Utc::now();
        let _ = conn.execute(
            "UPDATE paired_clients SET last_used_at = ?1 WHERE id = ?2",
            params![now.to_rfc3339(), id],
        );

        let created_at = DateTime::parse_from_rfc3339(&created_str)
            .map(|d| d.with_timezone(&Utc))
            .unwrap_or(now);

        Ok(PairedClientRecord {
            id,
            client_name,
            browser_hint,
            created_at,
            last_used_at: now,
            revoked: false,
        })
    }

    /// Rotates a paired client's credential, invalidating the old token hash atomically.
    pub fn rotate_api_token(&self, client_id: &str) -> Result<String, SocialDlError> {
        let new_token = generate_api_token();
        let new_hash = sha256_hex(&new_token);
        let now = Utc::now();

        let conn = self
            .conn
            .lock()
            .map_err(|_| SocialDlError::Storage("Storage mutex poisoned".into()))?;

        let updated = conn.execute(
            "UPDATE paired_clients SET token_hash = ?1, last_used_at = ?2 WHERE id = ?3 AND revoked = 0",
            params![new_hash, now.to_rfc3339(), client_id],
        )?;

        if updated == 0 {
            return Err(SocialDlError::Unauthorized);
        }
        Ok(new_token)
    }

    pub fn list_paired_clients(&self) -> Result<Vec<PairedClientRecord>, SocialDlError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| SocialDlError::Storage("Storage mutex poisoned".into()))?;

        let mut stmt = conn.prepare(
            "SELECT id, client_name, browser_hint, created_at, last_used_at, revoked
             FROM paired_clients ORDER BY created_at DESC",
        )?;

        let rows = stmt.query_map([], |r| {
            let created_str: String = r.get(3)?;
            let used_str: String = r.get(4)?;
            let now = Utc::now();
            Ok(PairedClientRecord {
                id: r.get(0)?,
                client_name: r.get(1)?,
                browser_hint: r.get(2)?,
                created_at: DateTime::parse_from_rfc3339(&created_str)
                    .map(|d| d.with_timezone(&Utc))
                    .unwrap_or(now),
                last_used_at: DateTime::parse_from_rfc3339(&used_str)
                    .map(|d| d.with_timezone(&Utc))
                    .unwrap_or(now),
                revoked: r.get::<_, i64>(5)? != 0,
            })
        })?;

        let mut list = Vec::new();
        for item in rows {
            list.push(item?);
        }
        Ok(list)
    }

    pub fn revoke_client(&self, client_id_or_all: &str) -> Result<usize, SocialDlError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| SocialDlError::Storage("Storage mutex poisoned".into()))?;

        let count = if client_id_or_all == "all" {
            conn.execute(
                "UPDATE paired_clients SET revoked = 1 WHERE revoked = 0",
                [],
            )?
        } else {
            conn.execute(
                "UPDATE paired_clients SET revoked = 1 WHERE id = ?1",
                params![client_id_or_all],
            )?
        };
        Ok(count)
    }

    pub fn upsert_task(&self, task: &DownloadTask) -> Result<(), SocialDlError> {
        let payload = serde_json::to_string(task)
            .map_err(|e| SocialDlError::Storage(format!("Task serialize error: {e}")))?;

        let conn = self
            .conn
            .lock()
            .map_err(|_| SocialDlError::Storage("Storage mutex poisoned".into()))?;

        conn.execute(
            "INSERT INTO tasks (id, canonical_url, platform_id, state, priority, payload_json, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(id) DO UPDATE SET
                state = excluded.state,
                priority = excluded.priority,
                payload_json = excluded.payload_json,
                updated_at = excluded.updated_at",
            params![
                task.id.to_string(),
                task.canonical_url,
                task.platform_id,
                task.state.as_str(),
                task.priority,
                payload,
                task.created_at.to_rfc3339(),
                task.updated_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    pub fn load_all_tasks(&self) -> Result<Vec<DownloadTask>, SocialDlError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| SocialDlError::Storage("Storage mutex poisoned".into()))?;

        let mut stmt =
            conn.prepare("SELECT payload_json FROM tasks ORDER BY priority DESC, created_at DESC")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;

        let mut tasks = Vec::new();
        for row in rows {
            let json_str = row?;
            if let Ok(task) = serde_json::from_str::<DownloadTask>(&json_str) {
                tasks.push(task);
            }
        }
        Ok(tasks)
    }

    /// Marks any task left in an active state after an unexpected shutdown as `Interrupted`.
    pub fn recover_interrupted_tasks(&self) -> Result<usize, SocialDlError> {
        let mut tasks = self.load_all_tasks()?;
        let mut recovered = 0usize;
        for task in &mut tasks {
            if task.state.is_active() || task.state == TaskState::Retrying {
                task.state = TaskState::Interrupted;
                task.progress.stage_label =
                    "Interrupted by unexpected shutdown (ready to retry)".into();
                task.updated_at = Utc::now();
                self.upsert_task(task)?;
                recovered += 1;
            }
        }
        Ok(recovered)
    }

    pub fn delete_task(&self, id: &Uuid) -> Result<bool, SocialDlError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| SocialDlError::Storage("Storage mutex poisoned".into()))?;
        let deleted = conn.execute("DELETE FROM tasks WHERE id = ?1", params![id.to_string()])?;
        Ok(deleted > 0)
    }

    pub fn clear_terminal_tasks(&self) -> Result<usize, SocialDlError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| SocialDlError::Storage("Storage mutex poisoned".into()))?;
        let deleted = conn.execute(
            "DELETE FROM tasks WHERE state IN ('completed', 'failed', 'cancelled')",
            [],
        )?;
        Ok(deleted)
    }

    pub fn clear_completed_only_tasks(&self) -> Result<usize, SocialDlError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| SocialDlError::Storage("Storage mutex poisoned".into()))?;
        let deleted = conn.execute("DELETE FROM tasks WHERE state = 'completed'", [])?;
        Ok(deleted)
    }

    pub fn clear_failed_tasks(&self) -> Result<usize, SocialDlError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| SocialDlError::Storage("Storage mutex poisoned".into()))?;
        let deleted = conn.execute(
            "DELETE FROM tasks WHERE state IN ('failed', 'cancelled', 'interrupted')",
            [],
        )?;
        Ok(deleted)
    }

    pub fn record_history(&self, entry: &HistoryRecord) -> Result<(), SocialDlError> {
        let files_json = serde_json::to_string(&entry.output_files)
            .map_err(|e| SocialDlError::Storage(format!("History serialize error: {e}")))?;
        let mode_json = serde_json::to_string(&entry.mode).unwrap_or_else(|_| "\"auto\"".into());

        let conn = self
            .conn
            .lock()
            .map_err(|_| SocialDlError::Storage("Storage mutex poisoned".into()))?;

        conn.execute(
            "INSERT INTO history (id, task_id, canonical_url, platform_id, title, author, mode, output_files_json, filesize_bytes, engine, completed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                entry.id.to_string(),
                entry.task_id.to_string(),
                entry.canonical_url,
                entry.platform_id,
                entry.title,
                entry.author,
                mode_json.trim_matches('"'),
                files_json,
                entry.filesize_bytes as i64,
                entry.engine.as_str(),
                entry.completed_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    pub fn find_existing_history_for_url(
        &self,
        canonical_url: &str,
    ) -> Result<Option<HistoryRecord>, SocialDlError> {
        let all = self.list_history(500)?;
        for rec in all {
            if rec.canonical_url == canonical_url
                && !rec.output_files.is_empty()
                && rec.output_files.iter().all(|f| Path::new(f).exists())
            {
                return Ok(Some(rec));
            }
        }
        Ok(None)
    }

    pub fn list_history(&self, limit: usize) -> Result<Vec<HistoryRecord>, SocialDlError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| SocialDlError::Storage("Storage mutex poisoned".into()))?;

        let mut stmt = conn.prepare(
            "SELECT id, task_id, canonical_url, platform_id, title, author, mode, output_files_json, filesize_bytes, engine, completed_at
             FROM history ORDER BY completed_at DESC LIMIT ?1",
        )?;

        let rows = stmt.query_map(params![limit as i64], |r| {
            let id_str: String = r.get(0)?;
            let task_str: String = r.get(1)?;
            let mode_str: String = r.get(6)?;
            let files_str: String = r.get(7)?;
            let engine_str: String = r.get(9)?;
            let completed_str: String = r.get(10)?;

            let mode = serde_json::from_str::<DownloadMode>(&format!("\"{mode_str}\""))
                .unwrap_or(DownloadMode::Auto);
            let output_files: Vec<String> = serde_json::from_str(&files_str).unwrap_or_default();
            let engine = match engine_str.as_str() {
                "gallery-dl" => EngineKind::GalleryDl,
                "direct-http" => EngineKind::DirectHttp,
                "mock" => EngineKind::Mock,
                _ => EngineKind::YtDlp,
            };

            Ok(HistoryRecord {
                id: Uuid::parse_str(&id_str).unwrap_or_else(|_| Uuid::new_v4()),
                task_id: Uuid::parse_str(&task_str).unwrap_or_else(|_| Uuid::new_v4()),
                canonical_url: r.get(2)?,
                platform_id: r.get(3)?,
                title: r.get(4)?,
                author: r.get(5)?,
                mode,
                output_files,
                filesize_bytes: r.get::<_, i64>(8)?.max(0) as u64,
                engine,
                completed_at: DateTime::parse_from_rfc3339(&completed_str)
                    .map(|d| d.with_timezone(&Utc))
                    .unwrap_or_else(|_| Utc::now()),
            })
        })?;

        let mut list = Vec::new();
        for item in rows {
            list.push(item?);
        }
        Ok(list)
    }

    pub fn delete_history_item(&self, id: &Uuid) -> Result<bool, SocialDlError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| SocialDlError::Storage("Storage mutex poisoned".into()))?;
        let deleted = conn.execute("DELETE FROM history WHERE id = ?1", params![id.to_string()])?;
        Ok(deleted > 0)
    }

    pub fn get_history_item(&self, id: &Uuid) -> Result<Option<HistoryRecord>, SocialDlError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| SocialDlError::Storage("Storage mutex poisoned".into()))?;

        let rec = conn
            .query_row(
                "SELECT id, task_id, canonical_url, platform_id, title, author, mode, output_files_json, filesize_bytes, engine, completed_at
                 FROM history WHERE id = ?1",
                params![id.to_string()],
                |r| {
                    let id_str: String = r.get(0)?;
                    let task_str: String = r.get(1)?;
                    let mode_str: String = r.get(6)?;
                    let files_str: String = r.get(7)?;
                    let engine_str: String = r.get(9)?;
                    let completed_str: String = r.get(10)?;

                    let mode = serde_json::from_str::<DownloadMode>(&format!("\"{mode_str}\""))
                        .unwrap_or(DownloadMode::Auto);
                    let output_files: Vec<String> =
                        serde_json::from_str(&files_str).unwrap_or_default();
                    let engine = match engine_str.as_str() {
                        "gallery-dl" => EngineKind::GalleryDl,
                        "direct-http" => EngineKind::DirectHttp,
                        "mock" => EngineKind::Mock,
                        _ => EngineKind::YtDlp,
                    };

                    Ok(HistoryRecord {
                        id: Uuid::parse_str(&id_str).unwrap_or_else(|_| Uuid::new_v4()),
                        task_id: Uuid::parse_str(&task_str).unwrap_or_else(|_| Uuid::new_v4()),
                        canonical_url: r.get(2)?,
                        platform_id: r.get(3)?,
                        title: r.get(4)?,
                        author: r.get(5)?,
                        mode,
                        output_files,
                        filesize_bytes: r.get::<_, i64>(8)?.max(0) as u64,
                        engine,
                        completed_at: DateTime::parse_from_rfc3339(&completed_str)
                            .map(|d| d.with_timezone(&Utc))
                            .unwrap_or_else(|_| Utc::now()),
                    })
                },
            )
            .optional()?;
        Ok(rec)
    }

    pub fn clear_history(&self, platform_filter: Option<&str>) -> Result<usize, SocialDlError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| SocialDlError::Storage("Storage mutex poisoned".into()))?;

        let deleted = match platform_filter {
            Some(pid) => {
                conn.execute("DELETE FROM history WHERE platform_id = ?1", params![pid])?
            }
            None => conn.execute("DELETE FROM history", [])?,
        };
        Ok(deleted)
    }
}

fn normalize_pairing_code(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn bundled_sqlite_is_patched_for_rustsec_2026_0459() {
        assert!(
            rusqlite::version_number() >= 3_054_000,
            "SQLite 3.54.0 or newer is required; found {}",
            rusqlite::version()
        );
    }
}
