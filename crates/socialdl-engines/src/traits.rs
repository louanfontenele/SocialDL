use async_trait::async_trait;
use socialdl_core::config::AppConfig;
use socialdl_core::error::SocialDlError;
use socialdl_core::models::{
    DownloadPreferences, EngineKind, MediaInspection, ProbeSummary, TaskProgress, TaskState,
};
use socialdl_core::platforms::ValidatedMediaUrl;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::watch;

pub type ProgressCallback = Arc<dyn Fn(TaskState, TaskProgress) + Send + Sync>;

#[derive(Clone)]
pub struct EngineDownloadContext {
    pub task_id: String,
    pub url: ValidatedMediaUrl,
    pub preferences: DownloadPreferences,
    pub fallback_media_url: Option<String>,
    pub title_hint: Option<String>,
    pub author_hint: Option<String>,
    pub staging_dir: PathBuf,
    pub final_base_dir: PathBuf,
    pub subdir_template: String,
    pub filename_template: String,
    pub timeout_seconds: u64,
    pub cancel_rx: watch::Receiver<bool>,
    pub on_progress: ProgressCallback,
}

#[derive(Debug, Clone)]
pub struct EngineDownloadResult {
    pub engine_used: EngineKind,
    pub title: Option<String>,
    pub author: Option<String>,
    pub thumbnail_url: Option<String>,
    pub resolved_direct_url: Option<String>,
    pub output_files: Vec<PathBuf>,
    pub probe_summary: Option<ProbeSummary>,
}

#[async_trait]
pub trait DownloadEngine: Send + Sync {
    fn kind(&self) -> EngineKind;

    async fn inspect(
        &self,
        url: &ValidatedMediaUrl,
        config: &AppConfig,
    ) -> Result<MediaInspection, SocialDlError>;

    async fn download(
        &self,
        ctx: EngineDownloadContext,
        config: &AppConfig,
    ) -> Result<EngineDownloadResult, SocialDlError>;
}

/// Terminates a spawned process and any child processes (such as FFmpeg spawned by yt-dlp).
pub async fn terminate_child_tree(child: &mut tokio::process::Child) {
    #[cfg(windows)]
    {
        if let Some(pid) = child.id() {
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            let _ = tokio::process::Command::new("taskkill")
                .args(["/F", "/T", "/PID", &pid.to_string()])
                .creation_flags(CREATE_NO_WINDOW)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .await;
        }
    }
    let _ = child.kill().await;
}
