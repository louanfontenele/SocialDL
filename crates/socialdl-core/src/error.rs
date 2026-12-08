use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorExplanation {
    pub code: String,
    pub message: String,
    pub component: String,
    pub possible_cause: String,
    pub remediation: String,
    pub retry_recommended: bool,
}

#[derive(Debug, Error)]
pub enum SocialDlError {
    #[error("Unsupported or unauthorized URL: {0}")]
    UnauthorizedUrl(String),

    #[error("Unsupported platform or domain: {0}")]
    UnsupportedPlatform(String),

    #[error("Security policy violation: {0}")]
    SecurityViolation(String),

    #[error("Authentication required or invalid credentials")]
    Unauthorized,

    #[error("Invalid or expired pairing code")]
    InvalidPairingCode,

    #[error("Rate limit exceeded")]
    RateLimited,

    #[error("Missing required dependency: {name}")]
    MissingDependency { name: String, hint: String },

    #[error("External tool execution failed ({tool}): {reason}")]
    EngineExecution {
        tool: String,
        reason: String,
        retryable: bool,
    },

    #[error("Operation timed out after {seconds}s in {component}")]
    Timeout { component: String, seconds: u64 },

    #[error("Task not found: {0}")]
    TaskNotFound(String),

    #[error("Invalid request parameter: {0}")]
    Validation(String),

    #[error("Platform requires user authentication: {platform}")]
    PlatformAuthRequired { platform: String, detail: String },

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Storage error: {0}")]
    Storage(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

impl SocialDlError {
    pub fn explain(&self) -> ErrorExplanation {
        match self {
            Self::UnauthorizedUrl(detail) => ErrorExplanation {
                code: "ERR_UNAUTHORIZED_URL".into(),
                message: format!("The submitted URL was rejected: {detail}"),
                component: "URL Validator / Security Guard".into(),
                possible_cause: "The URL uses a disallowed protocol, non-standard port, private IP address, or invalid syntax.".into(),
                remediation: "Submit a valid HTTPS URL pointing directly to a registered social media post.".into(),
                retry_recommended: false,
            },
            Self::UnsupportedPlatform(domain) => ErrorExplanation {
                code: "ERR_UNSUPPORTED_PLATFORM".into(),
                message: format!("Domain '{domain}' is not a registered SocialDL platform."),
                component: "Platform Registry".into(),
                possible_cause: "SocialDL intentionally restricts downloads to registered social media platforms and cannot be used as an arbitrary site downloader.".into(),
                remediation: "Check the supported platforms list in the Diagnostics or Platforms view.".into(),
                retry_recommended: false,
            },
            Self::SecurityViolation(detail) => ErrorExplanation {
                code: "ERR_SECURITY_VIOLATION".into(),
                message: format!("Request blocked by local security policy: {detail}"),
                component: "Local API Security Layer".into(),
                possible_cause: "Invalid Host header, forbidden path traversal attempt, non-loopback bind attempt, or disallowed origin.".into(),
                remediation: "Ensure requests originate from the paired SocialDL Userscript against 127.0.0.1 or [::1].".into(),
                retry_recommended: false,
            },
            Self::Unauthorized => ErrorExplanation {
                code: "ERR_UNAUTHORIZED".into(),
                message: "Local API authentication failed.".into(),
                component: "Authentication Guard".into(),
                possible_cause: "The Userscript is not paired yet, or its token was revoked.".into(),
                remediation: "Run `socialdl pair` in your terminal (or check the bridge console) and enter the temporary pairing code in the SocialDL browser panel.".into(),
                retry_recommended: false,
            },
            Self::InvalidPairingCode => ErrorExplanation {
                code: "ERR_INVALID_PAIRING_CODE".into(),
                message: "The pairing code is invalid, already used, or expired.".into(),
                component: "Pairing Service".into(),
                possible_cause: "Pairing codes expire after 5 minutes and can only be redeemed once.".into(),
                remediation: "Generate a fresh pairing code with `socialdl pair` and submit it immediately.".into(),
                retry_recommended: true,
            },
            Self::RateLimited => ErrorExplanation {
                code: "ERR_RATE_LIMITED".into(),
                message: "Too many local API requests in a short window.".into(),
                component: "Rate Limiter".into(),
                possible_cause: "Burst of automated requests or repeated failed pairing attempts.".into(),
                remediation: "Wait a few seconds before sending additional requests.".into(),
                retry_recommended: true,
            },
            Self::MissingDependency { name, hint } => ErrorExplanation {
                code: "ERR_MISSING_DEPENDENCY".into(),
                message: format!("Required tool '{name}' is not installed or could not be found."),
                component: "Dependency Manager".into(),
                possible_cause: format!("'{name}' is not in PATH, portable tools folder, or custom configured path."),
                remediation: hint.clone(),
                retry_recommended: true,
            },
            Self::EngineExecution {
                tool,
                reason,
                retryable,
            } => ErrorExplanation {
                code: "ERR_ENGINE_EXECUTION".into(),
                message: format!("{tool} failed while processing media: {reason}"),
                component: format!("Download Engine ({tool})"),
                possible_cause: "Network interruption, upstream platform layout change, private/restricted post, or outdated extractor binary.".into(),
                remediation: format!("Update '{tool}' in the Dependencies tab, verify the post is accessible, and check cookie settings if login is required."),
                retry_recommended: *retryable,
            },
            Self::Timeout { component, seconds } => ErrorExplanation {
                code: "ERR_TIMEOUT".into(),
                message: format!("{component} timed out after {seconds} seconds."),
                component: component.clone(),
                possible_cause: "Slow upstream CDN connection or stalled external process.".into(),
                remediation: "Check your internet connection or increase the task timeout in Settings, then retry.".into(),
                retry_recommended: true,
            },
            Self::TaskNotFound(id) => ErrorExplanation {
                code: "ERR_TASK_NOT_FOUND".into(),
                message: format!("Download task '{id}' was not found."),
                component: "Queue Manager".into(),
                possible_cause: "The task ID does not exist or was cleared from storage.".into(),
                remediation: "Refresh the queue list and submit a new task if needed.".into(),
                retry_recommended: false,
            },
            Self::Validation(msg) => ErrorExplanation {
                code: "ERR_VALIDATION".into(),
                message: msg.clone(),
                component: "Request Validator".into(),
                possible_cause: "One or more request parameters are out of range or incompatible.".into(),
                remediation: "Adjust the selected format, quality, or template settings and try again.".into(),
                retry_recommended: false,
            },
            Self::PlatformAuthRequired { platform, detail } => ErrorExplanation {
                code: "ERR_PLATFORM_AUTH_REQUIRED".into(),
                message: format!("{platform} requires authentication to access this media."),
                component: format!("Platform Adapter ({platform})"),
                possible_cause: detail.clone(),
                remediation: "Open SocialDL Settings -> Cookie Source and import a Netscape cookies.txt file (recommended for Brave/Chrome on Windows) or select Browser Profile Cookies, then retry.".into(),
                retry_recommended: true,
            },
            Self::Config(msg) => ErrorExplanation {
                code: "ERR_CONFIG".into(),
                message: format!("Configuration failure: {msg}"),
                component: "Configuration Manager".into(),
                possible_cause: "Corrupted TOML configuration file or unwritable configuration directory.".into(),
                remediation: "Verify permissions on the SocialDL config directory or reset invalid fields.".into(),
                retry_recommended: false,
            },
            Self::Storage(msg) => ErrorExplanation {
                code: "ERR_STORAGE".into(),
                message: format!("Local database failure: {msg}"),
                component: "SQLite Storage Manager".into(),
                possible_cause: "Disk full, locked database file, or insufficient directory permissions.".into(),
                remediation: "Ensure free disk space and write access to the SocialDL data folder.".into(),
                retry_recommended: true,
            },
            Self::Io(err) => ErrorExplanation {
                code: "ERR_IO".into(),
                message: format!("Filesystem I/O error: {err}"),
                component: "Filesystem / Storage".into(),
                possible_cause: "Disk full, permission denied, or missing destination directory.".into(),
                remediation: "Check available disk space and verify write permissions on your configured download directory.".into(),
                retry_recommended: true,
            },
        }
    }
}

impl From<rusqlite::Error> for SocialDlError {
    fn from(value: rusqlite::Error) -> Self {
        Self::Storage(value.to_string())
    }
}
