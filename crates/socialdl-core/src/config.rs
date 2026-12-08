use crate::error::SocialDlError;
use crate::models::{CookiePolicy, DownloadPreferences};
use directories::{ProjectDirs, UserDirs};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const DEFAULT_PORT: u16 = 9847;
pub const PROTOCOL_VERSION: &str = "1.0";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateChannel {
    Stable,
    Nightly,
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrganizationPreset {
    ByPlatformAndAuthor,
    ByPlatform,
    ByMediaType,
    ByDate,
    FlatGlobal,
    Custom,
}

impl OrganizationPreset {
    pub fn subdir_template(&self, custom: &str) -> String {
        match self {
            Self::ByPlatformAndAuthor => "{platform}/{author}".into(),
            Self::ByPlatform => "{platform}".into(),
            Self::ByMediaType => "{media_type}".into(),
            Self::ByDate => "{date}".into(),
            Self::FlatGlobal => String::new(),
            Self::Custom => custom.to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkConfig {
    #[serde(default = "default_host")]
    pub host: String,
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default)]
    pub enable_ipv6_loopback: bool,
    #[serde(default = "default_rate_limit")]
    pub requests_per_minute: u32,
}

fn default_host() -> String {
    "127.0.0.1".into()
}
fn default_port() -> u16 {
    DEFAULT_PORT
}
fn default_rate_limit() -> u32 {
    240
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self {
            host: default_host(),
            port: default_port(),
            enable_ipv6_loopback: false,
            requests_per_minute: default_rate_limit(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueueConfig {
    #[serde(default = "default_concurrency")]
    pub max_concurrent_downloads: usize,
    #[serde(default = "default_retries")]
    pub max_retries: u32,
    #[serde(default = "default_timeout_secs")]
    pub task_timeout_seconds: u64,
    #[serde(default = "default_true")]
    pub prevent_duplicates: bool,
    pub global_speed_limit_kbps: Option<u64>,
}

fn default_concurrency() -> usize {
    2
}
fn default_retries() -> u32 {
    2
}
fn default_timeout_secs() -> u64 {
    1800
}
fn default_true() -> bool {
    true
}

impl Default for QueueConfig {
    fn default() -> Self {
        Self {
            max_concurrent_downloads: default_concurrency(),
            max_retries: default_retries(),
            task_timeout_seconds: default_timeout_secs(),
            prevent_duplicates: true,
            global_speed_limit_kbps: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoragePathsConfig {
    pub download_dir: PathBuf,
    #[serde(default = "default_org_preset")]
    pub organization: OrganizationPreset,
    #[serde(default)]
    pub custom_subdir_template: String,
    #[serde(default = "default_filename_template")]
    pub filename_template: String,
}

fn default_org_preset() -> OrganizationPreset {
    OrganizationPreset::ByPlatformAndAuthor
}
fn default_filename_template() -> String {
    "{title} [{id}]".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DependencyPathsConfig {
    pub yt_dlp_path: Option<String>,
    pub ffmpeg_path: Option<String>,
    pub ffprobe_path: Option<String>,
    pub gallery_dl_path: Option<String>,
    pub deno_path: Option<String>,
    #[serde(default = "default_update_channel")]
    pub update_channel: UpdateChannel,
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    #[serde(default)]
    pub auto_update_managed: bool,
}

fn default_update_channel() -> UpdateChannel {
    UpdateChannel::Stable
}

impl Default for DependencyPathsConfig {
    fn default() -> Self {
        Self {
            yt_dlp_path: None,
            ffmpeg_path: None,
            ffprobe_path: None,
            gallery_dl_path: None,
            deno_path: None,
            update_channel: UpdateChannel::Stable,
            auto_check_updates: true,
            auto_update_managed: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrowserCookieSource {
    Chrome,
    Chromium,
    Brave,
    Edge,
    Firefox,
    Vivaldi,
    Opera,
}

impl BrowserCookieSource {
    pub fn as_ytdlp_arg(&self) -> &'static str {
        match self {
            Self::Chrome => "chrome",
            Self::Chromium => "chromium",
            Self::Brave => "brave",
            Self::Edge => "edge",
            Self::Firefox => "firefox",
            Self::Vivaldi => "vivaldi",
            Self::Opera => "opera",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SocialAuthConfig {
    #[serde(default = "default_cookie_policy")]
    pub cookie_policy: CookiePolicy,
    pub browser_source: Option<BrowserCookieSource>,
    pub browser_profile_name: Option<String>,
    pub cookie_file_path: Option<String>,
}

fn default_cookie_policy() -> CookiePolicy {
    CookiePolicy::None
}

impl Default for SocialAuthConfig {
    fn default() -> Self {
        Self {
            cookie_policy: CookiePolicy::None,
            browser_source: None,
            browser_profile_name: None,
            cookie_file_path: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiPreferencesConfig {
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default)]
    pub private_mode: bool,
    #[serde(default = "default_true")]
    pub desktop_notifications: bool,
}

fn default_language() -> String {
    "en-US".into()
}
fn default_theme() -> String {
    "system".into()
}

impl Default for UiPreferencesConfig {
    fn default() -> Self {
        Self {
            language: default_language(),
            theme: default_theme(),
            private_mode: false,
            desktop_notifications: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default = "default_schema_version")]
    pub config_version: u32,
    #[serde(default)]
    pub network: NetworkConfig,
    #[serde(default)]
    pub queue: QueueConfig,
    pub paths: StoragePathsConfig,
    #[serde(default)]
    pub dependencies: DependencyPathsConfig,
    #[serde(default)]
    pub auth: SocialAuthConfig,
    #[serde(default)]
    pub ui: UiPreferencesConfig,
    #[serde(default)]
    pub defaults: DownloadPreferences,
    #[serde(default)]
    pub platform_overrides: HashMap<String, DownloadPreferences>,
}

fn default_schema_version() -> u32 {
    1
}

#[derive(Debug, Clone)]
pub struct AppDirectories {
    pub portable: bool,
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub temp_dir: PathBuf,
    pub managed_tools_dir: PathBuf,
    pub portable_tools_dir: PathBuf,
}

impl AppDirectories {
    pub fn resolve(force_portable: bool) -> Result<Self, SocialDlError> {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));

        let portable_marker = exe_dir.join("portable.marker");
        let portable_folder = exe_dir.join("portable-data");
        let is_portable = force_portable || portable_marker.exists() || portable_folder.exists();

        let (config_dir, data_dir, temp_dir) = if is_portable {
            let base = portable_folder;
            (base.join("config"), base.join("data"), base.join("temp"))
        } else if let Some(proj) = ProjectDirs::from("io", "socialdl", "SocialDL") {
            (
                proj.config_dir().to_path_buf(),
                proj.data_local_dir().to_path_buf(),
                std::env::temp_dir().join("socialdl"),
            )
        } else {
            let fallback = exe_dir.join(".socialdl-data");
            (
                fallback.join("config"),
                fallback.join("data"),
                fallback.join("temp"),
            )
        };

        let managed_tools_dir = data_dir.join("tools");
        let portable_tools_dir = exe_dir.join("tools");

        std::fs::create_dir_all(&config_dir)?;
        std::fs::create_dir_all(&data_dir)?;
        std::fs::create_dir_all(&temp_dir)?;
        std::fs::create_dir_all(&managed_tools_dir)?;

        Ok(Self {
            portable: is_portable,
            config_dir,
            data_dir,
            temp_dir,
            managed_tools_dir,
            portable_tools_dir,
        })
    }

    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.toml")
    }

    pub fn database_file(&self) -> PathBuf {
        self.data_dir.join("socialdl.sqlite")
    }

    pub fn lock_file(&self) -> PathBuf {
        self.data_dir.join("bridge.lock")
    }

    pub fn default_download_dir(&self) -> PathBuf {
        if self.portable {
            if let Ok(exe) = std::env::current_exe()
                && let Some(dir) = exe.parent()
            {
                return dir.join("Downloads");
            }
        }
        if let Some(user_dirs) = UserDirs::new()
            && let Some(dl) = user_dirs.download_dir()
        {
            return dl.join("SocialDL");
        }
        self.data_dir.join("Downloads")
    }
}

impl AppConfig {
    pub fn default_for_dirs(dirs: &AppDirectories) -> Self {
        Self {
            config_version: 1,
            network: NetworkConfig::default(),
            queue: QueueConfig::default(),
            paths: StoragePathsConfig {
                download_dir: dirs.default_download_dir(),
                organization: OrganizationPreset::ByPlatformAndAuthor,
                custom_subdir_template: String::new(),
                filename_template: default_filename_template(),
            },
            dependencies: DependencyPathsConfig::default(),
            auth: SocialAuthConfig::default(),
            ui: UiPreferencesConfig::default(),
            defaults: DownloadPreferences::default(),
            platform_overrides: HashMap::new(),
        }
    }

    pub fn load_or_create(dirs: &AppDirectories) -> Result<Self, SocialDlError> {
        let path = dirs.config_file();
        if !path.exists() {
            let cfg = Self::default_for_dirs(dirs);
            cfg.save_atomic(&path)?;
            return Ok(cfg);
        }

        let content = std::fs::read_to_string(&path)
            .map_err(|e| SocialDlError::Config(format!("Failed reading {}: {e}", path.display())))?;
        let mut cfg: Self = toml::from_str(&content)
            .map_err(|e| SocialDlError::Config(format!("Invalid TOML in {}: {e}", path.display())))?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&mut self) -> Result<(), SocialDlError> {
        if self.network.host != "127.0.0.1"
            && self.network.host != "::1"
            && self.network.host != "localhost"
        {
            return Err(SocialDlError::SecurityViolation(format!(
                "Configured host '{}' is not loopback",
                self.network.host
            )));
        }
        if self.network.port == 0 {
            return Err(SocialDlError::Config("Port cannot be 0".into()));
        }
        self.queue.max_concurrent_downloads = self.queue.max_concurrent_downloads.clamp(1, 8);
        self.queue.max_retries = self.queue.max_retries.min(10);
        self.queue.task_timeout_seconds = self.queue.task_timeout_seconds.clamp(15, 86_400);

        if self.paths.filename_template.contains("..")
            || self.paths.custom_subdir_template.contains("..")
        {
            return Err(SocialDlError::SecurityViolation(
                "Path traversal '..' is prohibited in path templates".into(),
            ));
        }

        Ok(())
    }

    pub fn save_atomic(&self, path: &Path) -> Result<(), SocialDlError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let serialized = toml::to_string_pretty(self)
            .map_err(|e| SocialDlError::Config(format!("Failed serializing config: {e}")))?;

        let tmp_path = path.with_extension("toml.tmp");
        {
            let mut file = std::fs::File::create(&tmp_path)?;
            file.write_all(serialized.as_bytes())?;
            file.sync_all()?;
        }
        std::fs::rename(&tmp_path, path)?;
        Ok(())
    }
}
