use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use socialdl_core::config::{AppConfig, AppDirectories, UpdateChannel};
use socialdl_core::error::SocialDlError;
use socialdl_core::models::{DependencyInfo, DependencySource, DiscoveredCandidate};
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;
use std::time::{Duration, Instant, UNIX_EPOCH};
use tokio::process::Command;

pub const MANAGED_TOOLS: &[&str] = &["yt-dlp", "ffmpeg", "ffprobe", "gallery-dl", "deno"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateCheckSummary {
    pub tool: String,
    pub installed_version: Option<String>,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub can_auto_install: bool,
    pub release_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallResult {
    pub tool: String,
    pub version: String,
    pub installed_path: String,
    pub sha256_verified: bool,
}

#[derive(Debug, Clone, Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
    assets: Vec<GithubAsset>,
}

#[derive(Debug, Clone, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
    digest: Option<String>,
}

const DISCOVERY_CACHE_TTL: Duration = Duration::from_secs(60);
const VERSION_CACHE_FILENAME: &str = "tool-versions-cache.json";

pub struct DependencyManager {
    dirs: AppDirectories,
    http: Client,
    version_cache: Mutex<HashMap<String, String>>,
    discovery_cache: Mutex<HashMap<String, (Instant, DependencyInfo)>>,
}

impl DependencyManager {
    pub fn new(dirs: AppDirectories) -> Result<Self, SocialDlError> {
        let http = Client::builder()
            .user_agent(format!("SocialDL/{}", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(300))
            .connect_timeout(Duration::from_secs(15))
            .build()
            .map_err(|e| SocialDlError::Config(format!("HTTP client init failed: {e}")))?;

        let disk_versions = load_disk_version_cache(&dirs.data_dir.join(VERSION_CACHE_FILENAME));

        Ok(Self {
            dirs,
            http,
            version_cache: Mutex::new(disk_versions),
            discovery_cache: Mutex::new(HashMap::new()),
        })
    }

    fn version_cache_path(&self) -> PathBuf {
        self.dirs.data_dir.join(VERSION_CACHE_FILENAME)
    }

    fn persist_version_cache(&self) {
        if let Ok(guard) = self.version_cache.lock() {
            save_disk_version_cache(&self.version_cache_path(), &guard);
        }
    }

    pub fn invalidate_discovery_cache(&self) {
        if let Ok(mut guard) = self.discovery_cache.lock() {
            guard.clear();
        }
    }

    pub fn active_tools_dir(&self) -> &Path {
        if self.dirs.portable {
            &self.dirs.portable_tools_dir
        } else {
            &self.dirs.managed_tools_dir
        }
    }

    /// Discovers all 5 dependencies concurrently following the 5-tier priority order:
    /// 1. Custom user path
    /// 2. System PATH
    /// 3. SocialDL portable tools directory
    /// 4. Known OS installation directories
    /// 5. SocialDL managed tools directory
    pub async fn discover_all(&self, config: &AppConfig) -> Vec<DependencyInfo> {
        let (ytdlp, ffmpeg, ffprobe, gallerydl, deno) = tokio::join!(
            self.discover_one("yt-dlp", true, config.dependencies.yt_dlp_path.as_deref()),
            self.discover_one("ffmpeg", true, config.dependencies.ffmpeg_path.as_deref()),
            self.discover_one("ffprobe", true, config.dependencies.ffprobe_path.as_deref()),
            self.discover_one(
                "gallery-dl",
                false,
                config.dependencies.gallery_dl_path.as_deref()
            ),
            self.discover_one("deno", false, config.dependencies.deno_path.as_deref()),
        );
        vec![ytdlp, ffmpeg, ffprobe, gallerydl, deno]
    }

    pub async fn resolve_binary_path(
        &self,
        name: &str,
        config: &AppConfig,
    ) -> Result<PathBuf, SocialDlError> {
        let custom = match name {
            "yt-dlp" => config.dependencies.yt_dlp_path.as_deref(),
            "ffmpeg" => config.dependencies.ffmpeg_path.as_deref(),
            "ffprobe" => config.dependencies.ffprobe_path.as_deref(),
            "gallery-dl" => config.dependencies.gallery_dl_path.as_deref(),
            "deno" => config.dependencies.deno_path.as_deref(),
            _ => None,
        };
        let info = self.discover_one(name, true, custom).await;
        if let Some(p) = info.selected_path {
            Ok(PathBuf::from(p))
        } else {
            Err(SocialDlError::MissingDependency {
                name: name.to_string(),
                hint: format!(
                    "Open SocialDL -> Dependencies and click 'Install {name}', or run `socialdl deps install {name}`."
                ),
            })
        }
    }

    pub async fn discover_one(
        &self,
        name: &str,
        required: bool,
        custom_path: Option<&str>,
    ) -> DependencyInfo {
        let cache_key = format!("{}|{}", name, custom_path.unwrap_or("").trim());
        if let Ok(guard) = self.discovery_cache.lock()
            && let Some((ts, cached)) = guard.get(&cache_key)
            && ts.elapsed() < DISCOVERY_CACHE_TTL
        {
            let mut info = cached.clone();
            info.required = required;
            return info;
        }

        let name_owned = name.to_string();
        let custom_owned = custom_path.map(|s| s.trim().to_string());
        let portable_dir = self.dirs.portable_tools_dir.clone();
        let managed_dir = self.dirs.managed_tools_dir.clone();

        // Offload blocking filesystem/WinGet directory enumeration off Tokio async worker threads
        let raw_candidates = tokio::task::spawn_blocking(move || {
            let bin_names = platform_binary_filenames(&name_owned);
            let mut candidates: Vec<(PathBuf, DependencySource)> = Vec::new();
            let mut seen = HashSet::new();

            // 1. Custom path configured by user
            if let Some(ref custom) = custom_owned
                && !custom.is_empty()
            {
                let p = PathBuf::from(custom);
                if p.is_file() && seen.insert(normalize_dedup_key(&p)) {
                    candidates.push((p, DependencySource::CustomUserPath));
                }
            }

            // 2. System PATH
            if let Some(path_var) = std::env::var_os("PATH") {
                for dir in std::env::split_paths(&path_var) {
                    for bin in &bin_names {
                        let candidate = dir.join(bin);
                        if candidate.is_file() && seen.insert(normalize_dedup_key(&candidate)) {
                            candidates.push((candidate, DependencySource::SystemPath));
                        }
                    }
                }
            }

            // 3. Portable SocialDL tools directory
            for bin in &bin_names {
                let candidate = portable_dir.join(bin);
                if candidate.is_file() && seen.insert(normalize_dedup_key(&candidate)) {
                    candidates.push((candidate, DependencySource::PortableDir));
                }
            }

            // 4. Known OS installation directories
            for dir in known_system_tool_dirs() {
                for bin in &bin_names {
                    let candidate = dir.join(bin);
                    if candidate.is_file() && seen.insert(normalize_dedup_key(&candidate)) {
                        candidates.push((candidate, DependencySource::KnownSystemDir));
                    }
                }
            }

            // 5. SocialDL managed tools directory
            for bin in &bin_names {
                let candidate = managed_dir.join(bin);
                if candidate.is_file() && seen.insert(normalize_dedup_key(&candidate)) {
                    candidates.push((candidate, DependencySource::ManagedBySocialDl));
                }
            }

            candidates
        })
        .await
        .unwrap_or_default();

        // Probe all uncached candidate binaries concurrently while preserving discovery priority order
        let mut versions: Vec<Option<String>> = vec![None; raw_candidates.len()];
        let mut join_set: tokio::task::JoinSet<(usize, String, Option<String>)> =
            tokio::task::JoinSet::new();

        for (idx, (path, _)) in raw_candidates.iter().enumerate() {
            let key = version_cache_key(name, path);
            if let Ok(guard) = self.version_cache.lock()
                && let Some(cached_ver) = guard.get(&key)
            {
                versions[idx] = Some(cached_ver.clone());
                continue;
            }
            let tool_name = name.to_string();
            let bin_path = path.clone();
            join_set.spawn(async move {
                let probed = probe_tool_version(&tool_name, &bin_path).await;
                (idx, key, probed)
            });
        }

        let mut cache_dirty = false;
        while let Some(joined) = join_set.join_next().await {
            if let Ok((idx, key, probed)) = joined {
                if let Some(ref ver) = probed
                    && let Ok(mut guard) = self.version_cache.lock()
                {
                    guard.insert(key, ver.clone());
                    cache_dirty = true;
                }
                versions[idx] = probed;
            }
        }
        if cache_dirty {
            self.persist_version_cache();
        }

        let mut discovered_candidates = Vec::with_capacity(raw_candidates.len());
        let mut selected: Option<(String, Option<String>, DependencySource)> = None;

        for ((path, source), version) in raw_candidates.into_iter().zip(versions) {
            let path_str = path.to_string_lossy().to_string();
            if version.is_some() && selected.is_none() {
                selected = Some((path_str.clone(), version.clone(), source));
            }
            discovered_candidates.push(DiscoveredCandidate {
                path: path_str,
                version,
                source,
            });
        }

        // If SocialDL has a managed tool installed and no explicit CustomUserPath was set,
        // prefer the newer managed tool if the system PATH candidate is older.
        if custom_path.is_none()
            && let Some(managed) = discovered_candidates
                .iter()
                .find(|c| c.source == DependencySource::ManagedBySocialDl && c.version.is_some())
            && let Some((_, ref cur_ver, cur_src)) = selected
            && cur_src != DependencySource::ManagedBySocialDl
            && is_version_newer(managed.version.as_deref(), cur_ver.as_deref())
        {
            selected = Some((
                managed.path.clone(),
                managed.version.clone(),
                managed.source,
            ));
        }

        let (selected_path, version, source) = match selected {
            Some((p, v, s)) => (Some(p), v, Some(s)),
            None => (None, None, None),
        };

        let available = selected_path.is_some();
        let notes = if available {
            None
        } else if can_install_portable_asset(name) {
            Some("Not found locally. Ready for 1-click verified portable installation.".into())
        } else {
            Some(package_manager_hint(name))
        };

        let info = DependencyInfo {
            name: name.to_string(),
            required,
            available,
            selected_path,
            version,
            architecture: Some(std::env::consts::ARCH.to_string()),
            source,
            compatible: available,
            update_available: None,
            discovered_candidates,
            notes,
        };

        if let Ok(mut guard) = self.discovery_cache.lock() {
            guard.insert(cache_key, (Instant::now(), info.clone()));
        }

        info
    }

    async fn fetch_all_latest_releases(
        &self,
        channel: UpdateChannel,
    ) -> HashMap<&'static str, GithubRelease> {
        // Query all 4 distinct upstream release feeds concurrently (ffmpeg & ffprobe share BtbN/FFmpeg-Builds)
        let (ytdlp, ffmpeg, gallerydl, deno) = tokio::join!(
            self.fetch_latest_release("yt-dlp", channel),
            self.fetch_latest_release("ffmpeg", channel),
            self.fetch_latest_release("gallery-dl", channel),
            self.fetch_latest_release("deno", channel),
        );

        let mut map = HashMap::with_capacity(5);
        if let Ok(r) = ytdlp {
            map.insert("yt-dlp", r);
        }
        if let Ok(r) = ffmpeg {
            map.insert("ffprobe", r.clone());
            map.insert("ffmpeg", r);
        }
        if let Ok(r) = gallerydl {
            map.insert("gallery-dl", r);
        }
        if let Ok(r) = deno {
            map.insert("deno", r);
        }
        map
    }

    /// Queries official release APIs concurrently to check for updates across dependencies.
    pub async fn check_for_updates(&self, config: &AppConfig) -> Vec<UpdateCheckSummary> {
        let (discovered, releases) = tokio::join!(
            self.discover_all(config),
            self.fetch_all_latest_releases(config.dependencies.update_channel),
        );
        let mut summaries = Vec::with_capacity(discovered.len());

        for dep in discovered {
            let release = releases.get(dep.name.as_str());
            let latest_version = release.and_then(|r| release_version(&dep.name, r));
            let update_available = match (&dep.version, &latest_version) {
                (Some(cur), Some(lat)) => is_remote_newer(cur, lat),
                (None, Some(_)) => false,
                _ => false,
            };

            summaries.push(UpdateCheckSummary {
                tool: dep.name.clone(),
                installed_version: dep.version,
                latest_version,
                update_available,
                can_auto_install: can_install_portable_asset(&dep.name),
                release_url: release.map(|r| r.html_url.clone()),
            });
        }

        summaries
    }

    /// Discovers dependencies and enriches them with live `update_available` version tags concurrently.
    pub async fn discover_with_updates(&self, config: &AppConfig) -> Vec<DependencyInfo> {
        let (mut deps, releases) = tokio::join!(
            self.discover_all(config),
            self.fetch_all_latest_releases(config.dependencies.update_channel),
        );
        for dep in &mut deps {
            if let Some(rel) = releases.get(dep.name.as_str()) {
                if let Some(latest) = release_version(&dep.name, rel)
                    && let Some(ref cur) = dep.version
                    && is_remote_newer(cur, &latest)
                {
                    dep.update_available = Some(latest);
                }
            }
        }
        deps
    }

    /// Downloads, verifies SHA-256 checksum, extracts (if needed), smoke-tests, and atomically installs
    /// or updates a registered dependency inside SocialDL's managed tools directory with backup rollback.
    pub async fn install_or_update<F>(
        &self,
        tool: &str,
        channel: UpdateChannel,
        mut on_progress: F,
    ) -> Result<InstallResult, SocialDlError>
    where
        F: FnMut(&str, Option<f64>) + Send,
    {
        if !MANAGED_TOOLS.contains(&tool) {
            return Err(SocialDlError::Validation(format!(
                "Unknown or unregistered dependency '{tool}'. Only registered tools can be installed."
            )));
        }

        let target_tool = if tool == "ffprobe" { "ffmpeg" } else { tool };
        if !can_install_portable_asset(target_tool) {
            return Err(SocialDlError::Validation(format!(
                "Automatic portable binary is not published for '{target_tool}' on {}/{}. {}",
                std::env::consts::OS,
                std::env::consts::ARCH,
                package_manager_hint(target_tool)
            )));
        }

        on_progress("Fetching official release metadata", Some(5.0));
        let release = self.fetch_latest_release(target_tool, channel).await?;

        let spec = select_asset_for_current_platform(target_tool, &release)?;
        let expected_sha256 = self
            .resolve_expected_sha256(&release, &spec.asset_name, spec.digest.as_deref())
            .await?;

        let tools_dir = self.active_tools_dir().to_path_buf();
        std::fs::create_dir_all(&tools_dir)?;

        let tmp_download = self
            .dirs
            .temp_dir
            .join(format!("{}.download.tmp", spec.asset_name));

        on_progress(&format!("Downloading {}", spec.asset_name), Some(15.0));
        let actual_sha256 = self
            .download_file_with_sha256(&spec.download_url, &tmp_download, &mut on_progress)
            .await?;

        on_progress("Verifying SHA-256 cryptographic checksum", Some(85.0));
        if !actual_sha256.eq_ignore_ascii_case(&expected_sha256) {
            let _ = std::fs::remove_file(&tmp_download);
            return Err(SocialDlError::SecurityViolation(format!(
                "SHA-256 checksum mismatch for {}! Expected {}, got {}. Aborting installation.",
                spec.asset_name, expected_sha256, actual_sha256
            )));
        }

        on_progress("Staging and verifying executable", Some(92.0));
        let installed_path = match spec.archive_kind {
            ArchiveKind::StandaloneBinary => {
                let dest_name = primary_binary_filename(target_tool);
                let dest_path = tools_dir.join(dest_name);
                atomic_install_binary(target_tool, &tmp_download, &dest_path).await?;
                dest_path
            }
            ArchiveKind::ZipSingleBinary { inner_name } => {
                let staged = self.dirs.temp_dir.join(format!("{target_tool}.staged"));
                extract_single_from_zip(&tmp_download, inner_name, &staged)?;
                let _ = std::fs::remove_file(&tmp_download);
                let dest_path = tools_dir.join(primary_binary_filename(target_tool));
                atomic_install_binary(target_tool, &staged, &dest_path).await?;
                dest_path
            }
            ArchiveKind::ZipFfmpegSuite => {
                let staged_ffmpeg = self.dirs.temp_dir.join("ffmpeg.staged.exe");
                let staged_ffprobe = self.dirs.temp_dir.join("ffprobe.staged.exe");
                extract_ending_with_from_zip(&tmp_download, "/bin/ffmpeg.exe", &staged_ffmpeg)?;
                extract_ending_with_from_zip(&tmp_download, "/bin/ffprobe.exe", &staged_ffprobe)?;
                let _ = std::fs::remove_file(&tmp_download);

                let dest_ffmpeg = tools_dir.join(primary_binary_filename("ffmpeg"));
                let dest_ffprobe = tools_dir.join(primary_binary_filename("ffprobe"));
                atomic_install_binary("ffmpeg", &staged_ffmpeg, &dest_ffmpeg).await?;
                atomic_install_binary("ffprobe", &staged_ffprobe, &dest_ffprobe).await?;
                if tool == "ffprobe" {
                    dest_ffprobe
                } else {
                    dest_ffmpeg
                }
            }
            ArchiveKind::TarXzFfmpegSuite => {
                let extract_dir = self.dirs.temp_dir.join("ffmpeg-extract");
                let _ = std::fs::remove_dir_all(&extract_dir);
                std::fs::create_dir_all(&extract_dir)?;
                extract_tar_xz(&tmp_download, &extract_dir).await?;
                let _ = std::fs::remove_file(&tmp_download);

                let found_ffmpeg =
                    find_file_recursive(&extract_dir, "ffmpeg").ok_or_else(|| {
                        SocialDlError::EngineExecution {
                            tool: "tar".into(),
                            reason: "ffmpeg binary not found in archive".into(),
                            retryable: false,
                        }
                    })?;
                let found_ffprobe =
                    find_file_recursive(&extract_dir, "ffprobe").ok_or_else(|| {
                        SocialDlError::EngineExecution {
                            tool: "tar".into(),
                            reason: "ffprobe binary not found in archive".into(),
                            retryable: false,
                        }
                    })?;

                let dest_ffmpeg = tools_dir.join("ffmpeg");
                let dest_ffprobe = tools_dir.join("ffprobe");
                atomic_install_binary("ffmpeg", &found_ffmpeg, &dest_ffmpeg).await?;
                atomic_install_binary("ffprobe", &found_ffprobe, &dest_ffprobe).await?;
                let _ = std::fs::remove_dir_all(&extract_dir);
                if tool == "ffprobe" {
                    dest_ffprobe
                } else {
                    dest_ffmpeg
                }
            }
        };

        self.invalidate_discovery_cache();
        let verified_version = self
            .probe_tool_version_cached(tool, &installed_path)
            .await
            .unwrap_or_else(|| normalize_version_tag(&release.tag_name));

        on_progress("Installation complete", Some(100.0));

        Ok(InstallResult {
            tool: tool.to_string(),
            version: verified_version,
            installed_path: installed_path.to_string_lossy().to_string(),
            sha256_verified: true,
        })
    }

    async fn fetch_latest_release(
        &self,
        tool: &str,
        channel: UpdateChannel,
    ) -> Result<GithubRelease, SocialDlError> {
        let (source_label, api_url) = match (tool, channel) {
            ("yt-dlp", UpdateChannel::Nightly) => (
                "yt-dlp/yt-dlp-nightly-builds",
                "https://api.github.com/repos/yt-dlp/yt-dlp-nightly-builds/releases/latest",
            ),
            ("yt-dlp", _) => (
                "yt-dlp/yt-dlp",
                "https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest",
            ),
            ("gallery-dl", _) => (
                "codeberg.org/mikf/gallery-dl",
                "https://codeberg.org/api/v1/repos/mikf/gallery-dl/releases/latest",
            ),
            ("deno", _) => (
                "denoland/deno",
                "https://api.github.com/repos/denoland/deno/releases/latest",
            ),
            ("ffmpeg" | "ffprobe", _) => (
                "FFmpeg-Builds/FFmpeg-Builds",
                "https://api.github.com/repos/FFmpeg-Builds/FFmpeg-Builds/releases?per_page=5",
            ),
            _ => {
                return Err(SocialDlError::Validation(format!(
                    "No official release feed configured for '{tool}'"
                )));
            }
        };

        let resp = self
            .http
            .get(api_url)
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|e| SocialDlError::EngineExecution {
                tool: "Dependency Updater".into(),
                reason: format!("Failed querying releases for {source_label}: {e}"),
                retryable: true,
            })?;

        if !resp.status().is_success() {
            return Err(SocialDlError::EngineExecution {
                tool: "Dependency Updater".into(),
                reason: format!(
                    "Official releases API returned HTTP {} for {source_label}",
                    resp.status()
                ),
                retryable: true,
            });
        }

        if matches!(tool, "ffmpeg" | "ffprobe") {
            let releases: Vec<GithubRelease> =
                resp.json()
                    .await
                    .map_err(|e| SocialDlError::EngineExecution {
                        tool: "Dependency Updater".into(),
                        reason: format!("Failed parsing FFmpeg releases: {e}"),
                        retryable: true,
                    })?;
            return releases
                .into_iter()
                .find(|r| {
                    r.tag_name.starts_with("autobuild-") && release_version(tool, r).is_some()
                })
                .ok_or_else(|| {
                    SocialDlError::Validation("No versioned FFmpeg build found".into())
                });
        }

        resp.json::<GithubRelease>()
            .await
            .map_err(|e| SocialDlError::EngineExecution {
                tool: "Dependency Updater".into(),
                reason: format!("Failed parsing release metadata for {source_label}: {e}"),
                retryable: false,
            })
    }

    async fn resolve_expected_sha256(
        &self,
        release: &GithubRelease,
        asset_name: &str,
        inline_digest: Option<&str>,
    ) -> Result<String, SocialDlError> {
        // 1. Prefer GitHub API's cryptographically computed `digest: "sha256:..."` if present
        if let Some(d) = inline_digest
            && let Some(hex_part) = d.strip_prefix("sha256:")
            && hex_part.len() == 64
        {
            return Ok(hex_part.to_ascii_lowercase());
        }

        // 2. Check official checksum files in the same release (`SHA2-256SUMS`, `checksums.sha256`, `<asset>.sha256sum`)
        let checksum_candidates = [
            format!("{asset_name}.sha256sum"),
            "SHA2-256SUMS".to_string(),
            "SHA256SUMS".to_string(),
            "checksums.sha256".to_string(),
        ];

        for candidate_name in checksum_candidates {
            if let Some(sum_asset) = release.assets.iter().find(|a| a.name == candidate_name) {
                let text = self
                    .http
                    .get(&sum_asset.browser_download_url)
                    .send()
                    .await
                    .map_err(|e| SocialDlError::EngineExecution {
                        tool: "Checksum Verifier".into(),
                        reason: format!("Failed downloading checksum manifest: {e}"),
                        retryable: true,
                    })?
                    .text()
                    .await
                    .map_err(|e| SocialDlError::EngineExecution {
                        tool: "Checksum Verifier".into(),
                        reason: format!("Invalid checksum manifest body: {e}"),
                        retryable: true,
                    })?;

                if let Some(found) = parse_sha256_manifest(&text, asset_name) {
                    return Ok(found);
                }
            }
        }

        Err(SocialDlError::SecurityViolation(format!(
            "No verifiable SHA-256 checksum published for asset '{asset_name}'; refusing unverified binary execution."
        )))
    }

    async fn download_file_with_sha256<F>(
        &self,
        url: &str,
        dest: &Path,
        on_progress: &mut F,
    ) -> Result<String, SocialDlError>
    where
        F: FnMut(&str, Option<f64>) + Send,
    {
        use futures_util::StreamExt;

        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let resp = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|e| SocialDlError::EngineExecution {
                tool: "Dependency Downloader".into(),
                reason: format!("Download request failed: {e}"),
                retryable: true,
            })?;

        if !resp.status().is_success() {
            return Err(SocialDlError::EngineExecution {
                tool: "Dependency Downloader".into(),
                reason: format!("Artifact download returned HTTP {}", resp.status()),
                retryable: true,
            });
        }

        let total = resp.content_length();
        let mut downloaded = 0u64;
        let mut last_reported_pct = 0u32;
        let mut hasher = Sha256::new();
        let mut file = std::fs::File::create(dest)?;
        let mut stream = resp.bytes_stream();

        while let Some(chunk_res) = stream.next().await {
            let chunk = chunk_res.map_err(|e| SocialDlError::EngineExecution {
                tool: "Dependency Downloader".into(),
                reason: format!("Stream interrupted: {e}"),
                retryable: true,
            })?;
            hasher.update(&chunk);
            file.write_all(&chunk)?;
            downloaded += chunk.len() as u64;

            if let Some(t) = total
                && t > 0
            {
                let pct = 15.0 + (downloaded as f64 / t as f64) * 68.0;
                let rounded = pct.round() as u32;
                if rounded >= last_reported_pct + 4 {
                    last_reported_pct = rounded;
                    on_progress("Downloading verified package", Some(pct));
                }
            }
        }
        file.sync_all()?;
        Ok(hex::encode(hasher.finalize()))
    }

    pub async fn probe_tool_version_cached(
        &self,
        name: &str,
        binary_path: &Path,
    ) -> Option<String> {
        let cache_key = version_cache_key(name, binary_path);

        if let Ok(guard) = self.version_cache.lock()
            && let Some(cached) = guard.get(&cache_key)
        {
            return Some(cached.clone());
        }

        let probed = probe_tool_version(name, binary_path).await;
        if let Some(ref ver) = probed {
            if let Ok(mut guard) = self.version_cache.lock() {
                guard.insert(cache_key, ver.clone());
            }
            self.persist_version_cache();
        }
        probed
    }
}

#[derive(Debug)]
enum ArchiveKind {
    StandaloneBinary,
    ZipSingleBinary { inner_name: &'static str },
    ZipFfmpegSuite,
    TarXzFfmpegSuite,
}

#[derive(Debug)]
struct SelectedAsset {
    asset_name: String,
    download_url: String,
    digest: Option<String>,
    archive_kind: ArchiveKind,
}

fn select_asset_for_current_platform(
    tool: &str,
    release: &GithubRelease,
) -> Result<SelectedAsset, SocialDlError> {
    let os = std::env::consts::OS;
    let arch = std::env::consts::ARCH;

    let (preferred_names, archive_kind): (&[&str], ArchiveKind) = match (tool, os, arch) {
        ("yt-dlp", "windows", "aarch64") => (
            &["yt-dlp_arm64.exe", "yt-dlp.exe"],
            ArchiveKind::StandaloneBinary,
        ),
        ("yt-dlp", "windows", _) => (&["yt-dlp.exe"], ArchiveKind::StandaloneBinary),
        ("yt-dlp", "linux", "x86_64") => (
            &["yt-dlp_linux", "yt-dlp_musllinux"],
            ArchiveKind::StandaloneBinary,
        ),
        ("yt-dlp", "linux", "aarch64") => (
            &["yt-dlp_linux_aarch64", "yt-dlp_musllinux_aarch64"],
            ArchiveKind::StandaloneBinary,
        ),
        ("yt-dlp", "macos", _) => (&["yt-dlp_macos"], ArchiveKind::StandaloneBinary),

        ("gallery-dl", "windows", _) => (&["gallery-dl.exe"], ArchiveKind::StandaloneBinary),
        ("gallery-dl", "linux", "x86_64") => (&["gallery-dl.bin"], ArchiveKind::StandaloneBinary),

        ("deno", "windows", "x86_64") => (
            &["deno-x86_64-pc-windows-msvc.zip"],
            ArchiveKind::ZipSingleBinary {
                inner_name: "deno.exe",
            },
        ),
        ("deno", "windows", "aarch64") => (
            &["deno-aarch64-pc-windows-msvc.zip"],
            ArchiveKind::ZipSingleBinary {
                inner_name: "deno.exe",
            },
        ),
        ("deno", "linux", "x86_64") => (
            &["deno-x86_64-unknown-linux-gnu.zip"],
            ArchiveKind::ZipSingleBinary { inner_name: "deno" },
        ),
        ("deno", "linux", "aarch64") => (
            &["deno-aarch64-unknown-linux-gnu.zip"],
            ArchiveKind::ZipSingleBinary { inner_name: "deno" },
        ),
        ("deno", "macos", "x86_64") => (
            &["deno-x86_64-apple-darwin.zip"],
            ArchiveKind::ZipSingleBinary { inner_name: "deno" },
        ),
        ("deno", "macos", "aarch64") => (
            &["deno-aarch64-apple-darwin.zip"],
            ArchiveKind::ZipSingleBinary { inner_name: "deno" },
        ),

        ("ffmpeg", "windows", "x86_64") => (
            &["ffmpeg-master-latest-win64-gpl.zip"],
            ArchiveKind::ZipFfmpegSuite,
        ),
        ("ffmpeg", "windows", "aarch64") => (
            &["ffmpeg-master-latest-winarm64-gpl.zip"],
            ArchiveKind::ZipFfmpegSuite,
        ),
        ("ffmpeg", "linux", "x86_64") => (
            &["ffmpeg-master-latest-linux64-gpl.tar.xz"],
            ArchiveKind::TarXzFfmpegSuite,
        ),
        ("ffmpeg", "linux", "aarch64") => (
            &["ffmpeg-master-latest-linuxarm64-gpl.tar.xz"],
            ArchiveKind::TarXzFfmpegSuite,
        ),

        _ => {
            return Err(SocialDlError::Validation(format!(
                "No standalone portable release asset mapped for {tool} on {os}/{arch}"
            )));
        }
    };

    for wanted in preferred_names {
        if let Some(asset) = release.assets.iter().find(|a| {
            a.name == *wanted
                || wanted
                    .strip_prefix("ffmpeg-master-latest-")
                    .is_some_and(|suffix| {
                        a.name.starts_with("ffmpeg-N-") && a.name.ends_with(&format!("-{suffix}"))
                    })
        }) {
            return Ok(SelectedAsset {
                asset_name: asset.name.clone(),
                download_url: asset.browser_download_url.clone(),
                digest: asset.digest.clone(),
                archive_kind,
            });
        }
    }

    Err(SocialDlError::EngineExecution {
        tool: "Dependency Updater".into(),
        reason: format!(
            "Official release {} did not contain expected asset {:?}",
            release.tag_name, preferred_names
        ),
        retryable: false,
    })
}

pub fn can_install_portable_asset(tool: &str) -> bool {
    let os = std::env::consts::OS;
    let arch = std::env::consts::ARCH;
    let effective = if tool == "ffprobe" { "ffmpeg" } else { tool };
    matches!(
        (effective, os, arch),
        ("yt-dlp", "windows" | "macos", _)
            | ("yt-dlp", "linux", "x86_64" | "aarch64")
            | ("gallery-dl", "windows", _)
            | ("gallery-dl", "linux", "x86_64")
            | ("deno", "windows" | "linux" | "macos", "x86_64" | "aarch64")
            | ("ffmpeg", "windows" | "linux", "x86_64" | "aarch64")
    )
}

fn package_manager_hint(tool: &str) -> String {
    match std::env::consts::OS {
        "macos" => format!("Install via Homebrew: `brew install {tool}`"),
        "linux" => format!(
            "Install via your distribution package manager (e.g., `apt install {tool}`, `pacman -S {tool}`, `dnf install {tool}`, or `pipx install {tool}`)"
        ),
        _ => format!(
            "Install via Winget (`winget install {tool}`) or place the binary in SocialDL's tools directory."
        ),
    }
}

pub fn parse_sha256_manifest(manifest: &str, target_filename: &str) -> Option<String> {
    for line in manifest.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(first) = parts.next() else {
            continue;
        };
        if first.len() == 64 && first.chars().all(|c| c.is_ascii_hexdigit()) {
            if let Some(rest) = parts.next() {
                let clean_name = rest.trim_start_matches('*').trim_start_matches("./");
                if clean_name == target_filename
                    || Path::new(clean_name).file_name().and_then(|n| n.to_str())
                        == Some(target_filename)
                {
                    return Some(first.to_ascii_lowercase());
                }
            } else {
                // Single-file `.sha256sum` containing only the digest
                return Some(first.to_ascii_lowercase());
            }
        }
    }
    None
}

async fn atomic_install_binary(
    tool: &str,
    staged_file: &Path,
    dest_path: &Path,
) -> Result<(), SocialDlError> {
    set_executable_permissions(staged_file)?;

    // Smoke-test staged binary BEFORE replacing existing working binary
    if probe_tool_version(tool, staged_file).await.is_none() {
        let _ = std::fs::remove_file(staged_file);
        return Err(SocialDlError::EngineExecution {
            tool: tool.to_string(),
            reason: "Downloaded binary failed post-verification version execution test".into(),
            retryable: false,
        });
    }

    let backup_path = dest_path.with_extension("bak");
    if dest_path.exists() {
        let _ = std::fs::remove_file(&backup_path);
        std::fs::rename(dest_path, &backup_path)?;
    }

    if let Err(err) = move_file_cross_fs(staged_file, dest_path) {
        // Atomic rollback from backup!
        if backup_path.exists() {
            let _ = std::fs::rename(&backup_path, dest_path);
        }
        return Err(SocialDlError::Io(err));
    }

    set_executable_permissions(dest_path)?;

    // Final verification on destination; rollback if failed
    if probe_tool_version(tool, dest_path).await.is_none() {
        let _ = std::fs::remove_file(dest_path);
        if backup_path.exists() {
            let _ = std::fs::rename(&backup_path, dest_path);
        }
        return Err(SocialDlError::EngineExecution {
            tool: tool.to_string(),
            reason: "Installed binary failed verification; rolled back to previous version".into(),
            retryable: false,
        });
    }

    let _ = std::fs::remove_file(&backup_path);
    Ok(())
}

fn move_file_cross_fs(src: &Path, dst: &Path) -> std::io::Result<()> {
    match std::fs::rename(src, dst) {
        Ok(()) => Ok(()),
        Err(_) => {
            std::fs::copy(src, dst)?;
            let _ = std::fs::remove_file(src);
            Ok(())
        }
    }
}

fn set_executable_permissions(path: &Path) -> Result<(), SocialDlError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(path)?.permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(path, perms)?;
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
    Ok(())
}

fn extract_single_from_zip(
    zip_path: &Path,
    inner_name: &str,
    dest: &Path,
) -> Result<(), SocialDlError> {
    let file = std::fs::File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| SocialDlError::EngineExecution {
        tool: "Zip Extractor".into(),
        reason: format!("Invalid zip archive: {e}"),
        retryable: false,
    })?;

    let mut entry = archive
        .by_name(inner_name)
        .map_err(|e| SocialDlError::EngineExecution {
            tool: "Zip Extractor".into(),
            reason: format!("Entry '{inner_name}' missing in zip: {e}"),
            retryable: false,
        })?;

    let mut out = std::fs::File::create(dest)?;
    std::io::copy(&mut entry, &mut out)?;
    out.sync_all()?;
    Ok(())
}

fn extract_ending_with_from_zip(
    zip_path: &Path,
    suffix: &str,
    dest: &Path,
) -> Result<(), SocialDlError> {
    let file = std::fs::File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| SocialDlError::EngineExecution {
        tool: "Zip Extractor".into(),
        reason: format!("Invalid zip archive: {e}"),
        retryable: false,
    })?;

    for idx in 0..archive.len() {
        let mut entry = archive
            .by_index(idx)
            .map_err(|e| SocialDlError::EngineExecution {
                tool: "Zip Extractor".into(),
                reason: e.to_string(),
                retryable: false,
            })?;
        let raw_name = entry.name().map_err(|e| SocialDlError::EngineExecution {
            tool: "Zip Extractor".into(),
            reason: format!("Invalid zip entry name: {e}"),
            retryable: false,
        })?;
        let normalized_name = raw_name.replace('\\', "/");
        if normalized_name.ends_with(suffix) {
            let mut out = std::fs::File::create(dest)?;
            std::io::copy(&mut entry, &mut out)?;
            out.sync_all()?;
            return Ok(());
        }
    }

    Err(SocialDlError::EngineExecution {
        tool: "Zip Extractor".into(),
        reason: format!("No file ending with '{suffix}' found in archive"),
        retryable: false,
    })
}

async fn extract_tar_xz(archive_path: &Path, dest_dir: &Path) -> Result<(), SocialDlError> {
    let mut cmd = Command::new("tar");
    cmd.arg("-xJf")
        .arg(archive_path)
        .arg("-C")
        .arg(dest_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());

    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let status = cmd
        .status()
        .await
        .map_err(|e| SocialDlError::EngineExecution {
            tool: "tar".into(),
            reason: format!("Failed invoking system `tar` to extract .tar.xz: {e}"),
            retryable: false,
        })?;

    if !status.success() {
        return Err(SocialDlError::EngineExecution {
            tool: "tar".into(),
            reason: "tar exited with non-zero status while extracting FFmpeg".into(),
            retryable: false,
        });
    }
    Ok(())
}

fn find_file_recursive(dir: &Path, exact_name: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            if let Some(found) = find_file_recursive(&p, exact_name) {
                return Some(found);
            }
        } else if p.file_name().and_then(|n| n.to_str()) == Some(exact_name) {
            return Some(p);
        }
    }
    None
}

fn primary_binary_filename(tool: &str) -> String {
    if cfg!(windows) {
        format!("{tool}.exe")
    } else {
        tool.to_string()
    }
}

fn platform_binary_filenames(tool: &str) -> Vec<String> {
    if cfg!(windows) {
        vec![format!("{tool}.exe"), format!("{tool}.cmd")]
    } else if tool == "gallery-dl" {
        vec!["gallery-dl".to_string(), "gallery-dl.bin".to_string()]
    } else {
        vec![tool.to_string()]
    }
}

fn known_system_tool_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    #[cfg(windows)]
    {
        if let Some(local_app) = std::env::var_os("LOCALAPPDATA") {
            let base = PathBuf::from(local_app);
            dirs.push(base.join("Microsoft").join("WinGet").join("Links"));
            dirs.push(base.join("Programs").join("SocialDL").join("tools"));

            // Also scan WinGet Packages directories directly because WinGet Links use NTFS
            // reparse aliases that may not appear in fresh subshells or non-PATH launches.
            let winget_pkgs = base.join("Microsoft").join("WinGet").join("Packages");
            if let Ok(entries) = std::fs::read_dir(&winget_pkgs) {
                for entry in entries.flatten() {
                    let pkg_dir = entry.path();
                    if pkg_dir.is_dir() {
                        dirs.push(pkg_dir.clone());
                        if let Ok(sub_entries) = std::fs::read_dir(&pkg_dir) {
                            for sub in sub_entries.flatten() {
                                let sub_path = sub.path();
                                if sub_path.is_dir() {
                                    dirs.push(sub_path.clone());
                                    let bin_sub = sub_path.join("bin");
                                    if bin_sub.is_dir() {
                                        dirs.push(bin_sub);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        if let Some(user_profile) = std::env::var_os("USERPROFILE") {
            let base = PathBuf::from(user_profile);
            dirs.push(base.join("scoop").join("shims"));
        }
        dirs.push(PathBuf::from(r"C:\ProgramData\chocolatey\bin"));
    }
    #[cfg(not(windows))]
    {
        dirs.push(PathBuf::from("/usr/local/bin"));
        dirs.push(PathBuf::from("/usr/bin"));
        dirs.push(PathBuf::from("/opt/homebrew/bin"));
        if let Some(home) = std::env::var_os("HOME") {
            let h = PathBuf::from(home);
            dirs.push(h.join(".local").join("bin"));
            dirs.push(h.join(".deno").join("bin"));
        }
    }
    dirs
}

fn normalize_dedup_key(p: &Path) -> String {
    let resolved = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let raw = resolved.to_string_lossy();
    let clean = raw.strip_prefix("\\\\?\\").unwrap_or(&raw);
    if cfg!(windows) {
        clean.to_ascii_lowercase()
    } else {
        clean.to_string()
    }
}

fn version_cache_key(name: &str, binary_path: &Path) -> String {
    let meta = std::fs::metadata(binary_path).ok();
    let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    let mtime_nanos = meta
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!(
        "{}|{}|{}|{}",
        name,
        normalize_dedup_key(binary_path),
        size,
        mtime_nanos
    )
}

fn load_disk_version_cache(path: &Path) -> HashMap<String, String> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<HashMap<String, String>>(&raw).ok())
        .unwrap_or_default()
}

fn save_disk_version_cache(path: &Path, map: &HashMap<String, String>) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(serialized) = serde_json::to_string(map) {
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, serialized).is_ok() {
            let _ = std::fs::rename(&tmp, path);
        }
    }
}

pub async fn probe_tool_version(name: &str, binary_path: &Path) -> Option<String> {
    let version_flag = match name {
        "ffmpeg" | "ffprobe" => "-version",
        _ => "--version",
    };

    let mut cmd = Command::new(binary_path);
    cmd.arg(version_flag)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    // Standalone PyInstaller binaries on Windows (such as yt-dlp.exe) unpack Python DLLs
    // into %TEMP%\_MEI* on cold runs and trigger Windows Defender scanning (6-18s).
    let output = tokio::time::timeout(Duration::from_secs(25), cmd.output())
        .await
        .ok()?
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    stdout
        .lines()
        .chain(stderr.lines())
        .find_map(|line| extract_clean_version(name, line.trim()))
}

fn extract_clean_version(name: &str, line: &str) -> Option<String> {
    let mut parts = line.split_whitespace();
    let first = parts.next()?;
    let token = match name {
        "ffmpeg" | "ffprobe" => {
            if first != name || parts.next()? != "version" {
                return None;
            }
            parts.next()?
        }
        "deno" => {
            if first != "deno" {
                return None;
            }
            parts.next()?
        }
        _ if first == name => parts.next()?,
        _ => first,
    };
    let clean = token.trim_start_matches('v');
    if !clean.starts_with(|c: char| c.is_ascii_digit()) && !clean.starts_with("N-") {
        return None;
    }
    Some(clean.to_string())
}

fn normalize_version_tag(tag: &str) -> String {
    tag.trim().trim_start_matches('v').to_string()
}

fn ffmpeg_build_number(version: &str) -> Option<u64> {
    version.strip_prefix("N-")?.split('-').next()?.parse().ok()
}

fn release_version(tool: &str, release: &GithubRelease) -> Option<String> {
    if matches!(tool, "ffmpeg" | "ffprobe") {
        return release.assets.iter().find_map(|asset| {
            let mut parts = asset.name.strip_prefix("ffmpeg-N-")?.split('-');
            let number = parts.next()?.parse::<u64>().ok()?;
            let commit = parts.next()?;
            if !commit.starts_with('g') || !commit[1..].chars().all(|c| c.is_ascii_hexdigit()) {
                return None;
            }
            Some(format!("N-{number}-{commit}"))
        });
    }
    Some(normalize_version_tag(&release.tag_name))
}

fn is_remote_newer(current: &str, latest: &str) -> bool {
    match (ffmpeg_build_number(current), ffmpeg_build_number(latest)) {
        (Some(cur), Some(lat)) => return lat > cur,
        (Some(_), None) | (None, Some(_)) => return false,
        (None, None) => {}
    }
    let cur = normalize_version_tag(current);
    let lat = normalize_version_tag(latest);
    if cur == lat || lat == "latest" {
        return false;
    }
    let current_parts = parse_numeric_segments(&cur);
    let latest_parts = parse_numeric_segments(&lat);
    !current_parts.is_empty() && !latest_parts.is_empty() && latest_parts > current_parts
}

fn is_version_newer(candidate: Option<&str>, current: Option<&str>) -> bool {
    match (candidate, current) {
        (Some(cand), Some(cur)) => is_remote_newer(cur, cand),
        (Some(_), None) => true,
        _ => false,
    }
}

fn parse_numeric_segments(ver: &str) -> Vec<u64> {
    // Never compare arbitrary build tags (e.g. BtbN "latest" / "autobuild-...") to releases.
    if !ver.starts_with(|c: char| c.is_ascii_digit()) {
        return Vec::new();
    }
    let release = ver.split(['-', '+']).next().unwrap_or(ver);
    let mut parts: Vec<u64> = release
        .split('.')
        .map(str::parse)
        .collect::<Result<_, _>>()
        .unwrap_or_default();
    while parts.last() == Some(&0) {
        parts.pop();
    }
    parts
}

#[cfg(test)]
mod version_tests {
    use super::*;

    #[test]
    fn parses_named_and_plain_versions_without_accepting_warnings() {
        assert_eq!(
            extract_clean_version("gallery-dl", "gallery-dl 1.30.0").as_deref(),
            Some("1.30.0")
        );
        assert_eq!(
            extract_clean_version("yt-dlp", "2026.12.09").as_deref(),
            Some("2026.12.09")
        );
        assert_eq!(
            extract_clean_version("yt-dlp", "WARNING: missing runtime"),
            None
        );
        assert_eq!(
            extract_clean_version("ffmpeg", "ffmpeg version N-123-gabcdef").as_deref(),
            Some("N-123-gabcdef")
        );
    }

    #[test]
    fn compares_release_versions_without_false_build_tag_updates() {
        assert!(is_remote_newer("1.29.9", "v1.30.0"));
        assert!(!is_remote_newer("9.1-full_build", "autobuild-2026-12-09"));
        assert!(!is_remote_newer("9.1", "9.1.0"));
        assert!(is_remote_newer("N-128000-gabc", "N-128001-gdef"));
        assert!(!is_remote_newer("9.1", "N-128001-gdef"));
    }
}
