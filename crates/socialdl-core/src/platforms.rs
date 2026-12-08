use crate::error::SocialDlError;
use crate::models::{EngineKind, MediaKind};
use serde::{Deserialize, Serialize};
use std::net::IpAddr;
use url::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlatformSupportStatus {
    Supported,
    Partial,
    ConditionalOnAuth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthRequirement {
    None,
    OptionalForHigherQualityOrPrivate,
    OftenRequired,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformCapabilities {
    pub videos: bool,
    pub audio: bool,
    pub images: bool,
    pub galleries: bool,
    pub subtitles: bool,
    pub thumbnails: bool,
    pub direct_stream_urls: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlatformDefinition {
    pub id: &'static str,
    pub name: &'static str,
    pub authorized_domains: &'static [&'static str],
    pub authorized_subdomains: &'static [&'static str],
    pub allow_artist_subdomains: bool,
    pub media_types: &'static [MediaKind],
    pub preferred_engine: EngineKind,
    pub fallback_engines: &'static [EngineKind],
    pub auth_requirement: AuthRequirement,
    pub capabilities: PlatformCapabilities,
    pub known_limitations: &'static str,
    pub support_status: PlatformSupportStatus,
}

#[derive(Debug, Clone)]
pub struct ValidatedMediaUrl {
    pub original: String,
    pub normalized: Url,
    pub canonical: String,
    pub platform: &'static PlatformDefinition,
}

static PLATFORMS: &[PlatformDefinition] = &[
    PlatformDefinition {
        id: "youtube",
        name: "YouTube",
        authorized_domains: &["youtube.com", "youtu.be", "youtube-nocookie.com"],
        authorized_subdomains: &["www", "m", "music"],
        allow_artist_subdomains: false,
        media_types: &[MediaKind::Video, MediaKind::Audio, MediaKind::Thumbnail],
        preferred_engine: EngineKind::YtDlp,
        fallback_engines: &[],
        auth_requirement: AuthRequirement::OptionalForHigherQualityOrPrivate,
        capabilities: PlatformCapabilities {
            videos: true,
            audio: true,
            images: false,
            galleries: false,
            subtitles: true,
            thumbnails: true,
            direct_stream_urls: true,
        },
        known_limitations: "DRM-protected movies/rentals and unauthorized paywalled streams are never supported. High-bitrate streams use separate video+audio tracks merged locally via FFmpeg.",
        support_status: PlatformSupportStatus::Supported,
    },
    PlatformDefinition {
        id: "youtube_shorts",
        name: "YouTube Shorts",
        authorized_domains: &["youtube.com"],
        authorized_subdomains: &["www", "m"],
        allow_artist_subdomains: false,
        media_types: &[MediaKind::Video, MediaKind::Audio, MediaKind::Thumbnail],
        preferred_engine: EngineKind::YtDlp,
        fallback_engines: &[],
        auth_requirement: AuthRequirement::None,
        capabilities: PlatformCapabilities {
            videos: true,
            audio: true,
            images: false,
            galleries: false,
            subtitles: true,
            thumbnails: true,
            direct_stream_urls: true,
        },
        known_limitations: "Vertical short-form videos routed through yt-dlp with FFmpeg remux.",
        support_status: PlatformSupportStatus::Supported,
    },
    PlatformDefinition {
        id: "instagram",
        name: "Instagram",
        authorized_domains: &["instagram.com", "instagr.am"],
        authorized_subdomains: &["www", "m"],
        allow_artist_subdomains: false,
        media_types: &[
            MediaKind::Video,
            MediaKind::Audio,
            MediaKind::Image,
            MediaKind::Gallery,
        ],
        preferred_engine: EngineKind::YtDlp,
        fallback_engines: &[EngineKind::GalleryDl],
        auth_requirement: AuthRequirement::OftenRequired,
        capabilities: PlatformCapabilities {
            videos: true,
            audio: true,
            images: true,
            galleries: true,
            subtitles: false,
            thumbnails: true,
            direct_stream_urls: true,
        },
        known_limitations: "Stories, private posts, and many carousels require an authorized user cookie session. Image carousels prefer gallery-dl.",
        support_status: PlatformSupportStatus::ConditionalOnAuth,
    },
    PlatformDefinition {
        id: "facebook",
        name: "Facebook",
        authorized_domains: &["facebook.com", "fb.watch", "fb.com"],
        authorized_subdomains: &["www", "m", "web", "mbasic"],
        allow_artist_subdomains: false,
        media_types: &[MediaKind::Video, MediaKind::Audio, MediaKind::Image],
        preferred_engine: EngineKind::YtDlp,
        fallback_engines: &[EngineKind::GalleryDl],
        auth_requirement: AuthRequirement::OptionalForHigherQualityOrPrivate,
        capabilities: PlatformCapabilities {
            videos: true,
            audio: true,
            images: true,
            galleries: false,
            subtitles: true,
            thumbnails: true,
            direct_stream_urls: true,
        },
        known_limitations: "Non-public posts require user cookies.",
        support_status: PlatformSupportStatus::Supported,
    },
    PlatformDefinition {
        id: "x_twitter",
        name: "X / Twitter",
        authorized_domains: &["x.com", "twitter.com"],
        authorized_subdomains: &["www", "mobile"],
        allow_artist_subdomains: false,
        media_types: &[
            MediaKind::Video,
            MediaKind::Audio,
            MediaKind::Image,
            MediaKind::Gif,
            MediaKind::Gallery,
        ],
        preferred_engine: EngineKind::YtDlp,
        fallback_engines: &[EngineKind::GalleryDl],
        auth_requirement: AuthRequirement::OptionalForHigherQualityOrPrivate,
        capabilities: PlatformCapabilities {
            videos: true,
            audio: true,
            images: true,
            galleries: true,
            subtitles: false,
            thumbnails: true,
            direct_stream_urls: true,
        },
        known_limitations: "Age-restricted or protected posts require authorized user cookies. Multi-image posts use gallery-dl.",
        support_status: PlatformSupportStatus::Supported,
    },
    PlatformDefinition {
        id: "tiktok",
        name: "TikTok",
        authorized_domains: &["tiktok.com"],
        authorized_subdomains: &["www", "m", "vm", "vt"],
        allow_artist_subdomains: false,
        media_types: &[
            MediaKind::Video,
            MediaKind::Audio,
            MediaKind::Image,
            MediaKind::Gallery,
        ],
        preferred_engine: EngineKind::YtDlp,
        fallback_engines: &[EngineKind::GalleryDl],
        auth_requirement: AuthRequirement::OptionalForHigherQualityOrPrivate,
        capabilities: PlatformCapabilities {
            videos: true,
            audio: true,
            images: true,
            galleries: true,
            subtitles: true,
            thumbnails: true,
            direct_stream_urls: true,
        },
        known_limitations: "Photo-mode slideshows require gallery-dl or recent yt-dlp versions.",
        support_status: PlatformSupportStatus::Supported,
    },
    PlatformDefinition {
        id: "reddit",
        name: "Reddit",
        authorized_domains: &["reddit.com", "redd.it"],
        authorized_subdomains: &["www", "old", "new", "np", "sh", "v", "i"],
        allow_artist_subdomains: false,
        media_types: &[
            MediaKind::Video,
            MediaKind::Audio,
            MediaKind::Image,
            MediaKind::Gif,
            MediaKind::Gallery,
        ],
        preferred_engine: EngineKind::YtDlp,
        fallback_engines: &[EngineKind::GalleryDl],
        auth_requirement: AuthRequirement::OptionalForHigherQualityOrPrivate,
        capabilities: PlatformCapabilities {
            videos: true,
            audio: true,
            images: true,
            galleries: true,
            subtitles: false,
            thumbnails: true,
            direct_stream_urls: true,
        },
        known_limitations: "v.redd.it DASH video and audio streams are combined automatically using FFmpeg.",
        support_status: PlatformSupportStatus::Supported,
    },
    PlatformDefinition {
        id: "pinterest",
        name: "Pinterest",
        authorized_domains: &["pinterest.com", "pin.it"],
        authorized_subdomains: &[
            "www", "br", "pt", "es", "fr", "de", "it", "jp", "uk", "ca", "au",
        ],
        allow_artist_subdomains: false,
        media_types: &[
            MediaKind::Video,
            MediaKind::Image,
            MediaKind::Gif,
            MediaKind::Gallery,
        ],
        preferred_engine: EngineKind::GalleryDl,
        fallback_engines: &[EngineKind::YtDlp],
        auth_requirement: AuthRequirement::OptionalForHigherQualityOrPrivate,
        capabilities: PlatformCapabilities {
            videos: true,
            audio: true,
            images: true,
            galleries: true,
            subtitles: false,
            thumbnails: true,
            direct_stream_urls: true,
        },
        known_limitations: "Original resolution pins prefer gallery-dl; video pins fall back to yt-dlp.",
        support_status: PlatformSupportStatus::Supported,
    },
    PlatformDefinition {
        id: "threads",
        name: "Threads",
        authorized_domains: &["threads.net", "threads.com"],
        authorized_subdomains: &["www"],
        allow_artist_subdomains: false,
        media_types: &[
            MediaKind::Video,
            MediaKind::Audio,
            MediaKind::Image,
            MediaKind::Gallery,
        ],
        preferred_engine: EngineKind::YtDlp,
        fallback_engines: &[EngineKind::GalleryDl],
        auth_requirement: AuthRequirement::OptionalForHigherQualityOrPrivate,
        capabilities: PlatformCapabilities {
            videos: true,
            audio: true,
            images: true,
            galleries: true,
            subtitles: false,
            thumbnails: true,
            direct_stream_urls: true,
        },
        known_limitations: "Extractor availability depends on upstream yt-dlp/gallery-dl releases and public post visibility.",
        support_status: PlatformSupportStatus::Partial,
    },
    PlatformDefinition {
        id: "bluesky",
        name: "Bluesky",
        authorized_domains: &["bsky.app"],
        authorized_subdomains: &["www"],
        allow_artist_subdomains: false,
        media_types: &[
            MediaKind::Video,
            MediaKind::Audio,
            MediaKind::Image,
            MediaKind::Gallery,
        ],
        preferred_engine: EngineKind::YtDlp,
        fallback_engines: &[EngineKind::GalleryDl],
        auth_requirement: AuthRequirement::None,
        capabilities: PlatformCapabilities {
            videos: true,
            audio: true,
            images: true,
            galleries: true,
            subtitles: false,
            thumbnails: true,
            direct_stream_urls: true,
        },
        known_limitations: "Image posts use gallery-dl; video posts use yt-dlp.",
        support_status: PlatformSupportStatus::Supported,
    },
    PlatformDefinition {
        id: "tumblr",
        name: "Tumblr",
        authorized_domains: &["tumblr.com"],
        authorized_subdomains: &["www"],
        allow_artist_subdomains: true,
        media_types: &[
            MediaKind::Video,
            MediaKind::Audio,
            MediaKind::Image,
            MediaKind::Gif,
            MediaKind::Gallery,
        ],
        preferred_engine: EngineKind::GalleryDl,
        fallback_engines: &[EngineKind::YtDlp],
        auth_requirement: AuthRequirement::OptionalForHigherQualityOrPrivate,
        capabilities: PlatformCapabilities {
            videos: true,
            audio: true,
            images: true,
            galleries: true,
            subtitles: false,
            thumbnails: true,
            direct_stream_urls: true,
        },
        known_limitations: "Dashboard-only blogs require user cookies.",
        support_status: PlatformSupportStatus::Supported,
    },
    PlatformDefinition {
        id: "twitch",
        name: "Twitch",
        authorized_domains: &["twitch.tv"],
        authorized_subdomains: &["www", "m", "clips"],
        allow_artist_subdomains: false,
        media_types: &[MediaKind::Video, MediaKind::Audio, MediaKind::Thumbnail],
        preferred_engine: EngineKind::YtDlp,
        fallback_engines: &[],
        auth_requirement: AuthRequirement::OptionalForHigherQualityOrPrivate,
        capabilities: PlatformCapabilities {
            videos: true,
            audio: true,
            images: false,
            galleries: false,
            subtitles: false,
            thumbnails: true,
            direct_stream_urls: true,
        },
        known_limitations: "Subscriber-only VODs require an authorized subscriber cookie.",
        support_status: PlatformSupportStatus::Supported,
    },
    PlatformDefinition {
        id: "vimeo",
        name: "Vimeo",
        authorized_domains: &["vimeo.com"],
        authorized_subdomains: &["www", "player"],
        allow_artist_subdomains: false,
        media_types: &[MediaKind::Video, MediaKind::Audio, MediaKind::Thumbnail],
        preferred_engine: EngineKind::YtDlp,
        fallback_engines: &[],
        auth_requirement: AuthRequirement::OptionalForHigherQualityOrPrivate,
        capabilities: PlatformCapabilities {
            videos: true,
            audio: true,
            images: false,
            galleries: false,
            subtitles: true,
            thumbnails: true,
            direct_stream_urls: true,
        },
        known_limitations: "Domain-restricted embeds or password-protected videos require authorized access.",
        support_status: PlatformSupportStatus::Supported,
    },
    PlatformDefinition {
        id: "dailymotion",
        name: "Dailymotion",
        authorized_domains: &["dailymotion.com", "dai.ly"],
        authorized_subdomains: &["www", "geo"],
        allow_artist_subdomains: false,
        media_types: &[MediaKind::Video, MediaKind::Audio, MediaKind::Thumbnail],
        preferred_engine: EngineKind::YtDlp,
        fallback_engines: &[],
        auth_requirement: AuthRequirement::None,
        capabilities: PlatformCapabilities {
            videos: true,
            audio: true,
            images: false,
            galleries: false,
            subtitles: true,
            thumbnails: true,
            direct_stream_urls: true,
        },
        known_limitations: "Geo-restricted content depends on local network availability.",
        support_status: PlatformSupportStatus::Supported,
    },
    PlatformDefinition {
        id: "vk",
        name: "VK",
        authorized_domains: &["vk.com", "vkvideo.ru"],
        authorized_subdomains: &["www", "m"],
        allow_artist_subdomains: false,
        media_types: &[
            MediaKind::Video,
            MediaKind::Audio,
            MediaKind::Image,
            MediaKind::Gallery,
        ],
        preferred_engine: EngineKind::YtDlp,
        fallback_engines: &[EngineKind::GalleryDl],
        auth_requirement: AuthRequirement::OptionalForHigherQualityOrPrivate,
        capabilities: PlatformCapabilities {
            videos: true,
            audio: true,
            images: true,
            galleries: true,
            subtitles: false,
            thumbnails: true,
            direct_stream_urls: true,
        },
        known_limitations: "Some walls and albums require authenticated session cookies.",
        support_status: PlatformSupportStatus::Partial,
    },
    PlatformDefinition {
        id: "flickr",
        name: "Flickr",
        authorized_domains: &["flickr.com", "flic.kr"],
        authorized_subdomains: &["www", "live"],
        allow_artist_subdomains: false,
        media_types: &[MediaKind::Image, MediaKind::Video, MediaKind::Gallery],
        preferred_engine: EngineKind::GalleryDl,
        fallback_engines: &[EngineKind::YtDlp],
        auth_requirement: AuthRequirement::OptionalForHigherQualityOrPrivate,
        capabilities: PlatformCapabilities {
            videos: true,
            audio: false,
            images: true,
            galleries: true,
            subtitles: false,
            thumbnails: true,
            direct_stream_urls: true,
        },
        known_limitations: "Respects photographer download permission tiers.",
        support_status: PlatformSupportStatus::Supported,
    },
    PlatformDefinition {
        id: "snapchat",
        name: "Snapchat",
        authorized_domains: &["snapchat.com"],
        authorized_subdomains: &["www", "story", "t"],
        allow_artist_subdomains: false,
        media_types: &[MediaKind::Video, MediaKind::Image],
        preferred_engine: EngineKind::YtDlp,
        fallback_engines: &[],
        auth_requirement: AuthRequirement::None,
        capabilities: PlatformCapabilities {
            videos: true,
            audio: true,
            images: true,
            galleries: false,
            subtitles: false,
            thumbnails: true,
            direct_stream_urls: true,
        },
        known_limitations: "Limited to public Spotlight and public Story web links.",
        support_status: PlatformSupportStatus::Partial,
    },
    PlatformDefinition {
        id: "bilibili",
        name: "Bilibili",
        authorized_domains: &["bilibili.com", "b23.tv"],
        authorized_subdomains: &["www", "m", "space"],
        allow_artist_subdomains: false,
        media_types: &[MediaKind::Video, MediaKind::Audio, MediaKind::Image],
        preferred_engine: EngineKind::YtDlp,
        fallback_engines: &[EngineKind::GalleryDl],
        auth_requirement: AuthRequirement::OptionalForHigherQualityOrPrivate,
        capabilities: PlatformCapabilities {
            videos: true,
            audio: true,
            images: true,
            galleries: false,
            subtitles: true,
            thumbnails: true,
            direct_stream_urls: true,
        },
        known_limitations: "1080p60/4K streams on Bilibili typically require an authenticated account cookie.",
        support_status: PlatformSupportStatus::Partial,
    },
    PlatformDefinition {
        id: "soundcloud",
        name: "SoundCloud",
        authorized_domains: &["soundcloud.com", "on.soundcloud.com"],
        authorized_subdomains: &["www", "m"],
        allow_artist_subdomains: false,
        media_types: &[MediaKind::Audio, MediaKind::Thumbnail],
        preferred_engine: EngineKind::YtDlp,
        fallback_engines: &[],
        auth_requirement: AuthRequirement::OptionalForHigherQualityOrPrivate,
        capabilities: PlatformCapabilities {
            videos: false,
            audio: true,
            images: false,
            galleries: false,
            subtitles: false,
            thumbnails: true,
            direct_stream_urls: true,
        },
        known_limitations: "Audio and cover artwork only; Go+ DRM preview-only tracks cannot be bypassed.",
        support_status: PlatformSupportStatus::Supported,
    },
    PlatformDefinition {
        id: "bandcamp",
        name: "Bandcamp",
        authorized_domains: &["bandcamp.com"],
        authorized_subdomains: &["www"],
        allow_artist_subdomains: true,
        media_types: &[MediaKind::Audio, MediaKind::Thumbnail],
        preferred_engine: EngineKind::YtDlp,
        fallback_engines: &[],
        auth_requirement: AuthRequirement::OptionalForHigherQualityOrPrivate,
        capabilities: PlatformCapabilities {
            videos: false,
            audio: true,
            images: false,
            galleries: false,
            subtitles: false,
            thumbnails: true,
            direct_stream_urls: true,
        },
        known_limitations: "Supports public streaming tracks and user-purchased collection items via authorized cookies.",
        support_status: PlatformSupportStatus::Supported,
    },
];

pub struct PlatformRegistry;

impl PlatformRegistry {
    pub fn all() -> &'static [PlatformDefinition] {
        PLATFORMS
    }

    pub fn find_by_id(id: &str) -> Option<&'static PlatformDefinition> {
        PLATFORMS.iter().find(|p| p.id == id)
    }

    /// Validates an Origin header value (e.g. `https://www.youtube.com`) against registered platforms.
    pub fn is_authorized_origin(origin: &str) -> bool {
        let Ok(parsed) = Url::parse(origin) else {
            return false;
        };
        if parsed.scheme() != "https" || parsed.port().is_some() {
            return false;
        }
        let Some(host) = parsed.host_str() else {
            return false;
        };
        Self::match_host_and_path(host, "/").is_some()
    }

    /// Strictly parses, validates against SSRF/injection, matches against registered platforms,
    /// upgrades http->https, and produces a clean canonical URL stripped of tracking parameters.
    pub fn validate_url(raw: &str) -> Result<ValidatedMediaUrl, SocialDlError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.len() > 2048 {
            return Err(SocialDlError::UnauthorizedUrl(
                "URL must be between 1 and 2048 characters".into(),
            ));
        }
        if trimmed.starts_with('-') || trimmed.chars().any(|c| c.is_control()) {
            return Err(SocialDlError::UnauthorizedUrl(
                "Control characters or leading hyphens are forbidden".into(),
            ));
        }

        let mut parsed = Url::parse(trimmed)
            .map_err(|e| SocialDlError::UnauthorizedUrl(format!("Invalid URL syntax: {e}")))?;

        match parsed.scheme() {
            "https" => {}
            "http" => {
                parsed
                    .set_scheme("https")
                    .map_err(|_| SocialDlError::UnauthorizedUrl("Cannot upgrade scheme".into()))?;
            }
            other => {
                return Err(SocialDlError::UnauthorizedUrl(format!(
                    "Disallowed protocol '{other}'; only HTTPS is allowed"
                )));
            }
        }

        if !parsed.username().is_empty() || parsed.password().is_some() {
            return Err(SocialDlError::UnauthorizedUrl(
                "Embedded credentials in URLs are forbidden".into(),
            ));
        }

        if let Some(port) = parsed.port()
            && port != 443
        {
            return Err(SocialDlError::UnauthorizedUrl(format!(
                "Custom port {port} is forbidden"
            )));
        }

        let host_raw = parsed
            .host_str()
            .ok_or_else(|| SocialDlError::UnauthorizedUrl("Missing hostname".into()))?
            .trim_end_matches('.')
            .to_ascii_lowercase();

        if host_raw == "localhost"
            || host_raw.ends_with(".local")
            || host_raw.ends_with(".internal")
            || host_raw.ends_with(".arpa")
            || host_raw.parse::<IpAddr>().is_ok()
            || matches!(parsed.host(), Some(url::Host::Ipv4(_) | url::Host::Ipv6(_)))
        {
            return Err(SocialDlError::UnauthorizedUrl(
                "IP literals and local/internal hostnames are strictly blocked (SSRF protection)"
                    .into(),
            ));
        }

        let platform = Self::match_host_and_path(&host_raw, parsed.path())
            .ok_or_else(|| SocialDlError::UnsupportedPlatform(host_raw.clone()))?;

        let canonical = canonicalize_url(&parsed, platform.id);

        Ok(ValidatedMediaUrl {
            original: trimmed.to_string(),
            normalized: parsed,
            canonical,
            platform,
        })
    }

    /// Validates an HTTPS media CDN asset URL (e.g. a high-resolution image `src` extracted from
    /// an authorized social post card) against an explicit allowlist of official social CDN domains.
    pub fn validate_social_cdn_asset_url(
        raw: &str,
        platform: &'static PlatformDefinition,
    ) -> Result<ValidatedMediaUrl, SocialDlError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.len() > 4096 {
            return Err(SocialDlError::UnauthorizedUrl(
                "Invalid CDN asset URL length".into(),
            ));
        }

        let parsed = Url::parse(trimmed)
            .map_err(|e| SocialDlError::UnauthorizedUrl(format!("Malformed CDN URL: {e}")))?;

        if parsed.scheme() != "https" {
            return Err(SocialDlError::UnauthorizedUrl(
                "Social CDN asset URL must use HTTPS".into(),
            ));
        }
        if !parsed.username().is_empty() || parsed.password().is_some() {
            return Err(SocialDlError::UnauthorizedUrl(
                "Embedded credentials in CDN URLs are forbidden".into(),
            ));
        }
        if let Some(port) = parsed.port()
            && port != 443
        {
            return Err(SocialDlError::UnauthorizedUrl(
                "Non-standard port in CDN URL is forbidden".into(),
            ));
        }

        let host = parsed
            .host_str()
            .ok_or_else(|| SocialDlError::UnauthorizedUrl("Missing CDN hostname".into()))?
            .trim_end_matches('.')
            .to_ascii_lowercase();

        if host.parse::<IpAddr>().is_ok()
            || matches!(parsed.host(), Some(url::Host::Ipv4(_) | url::Host::Ipv6(_)))
        {
            return Err(SocialDlError::UnauthorizedUrl(
                "IP literals in CDN URLs are strictly blocked".into(),
            ));
        }

        const EXACT_SOCIAL_CDNS: &[&str] = &[
            "pbs.twimg.com",
            "ton.twimg.com",
            "i.redd.it",
            "preview.redd.it",
            "external-preview.redd.it",
            "i.pinimg.com",
            "cdn.bsky.app",
            "live.staticflickr.com",
            "i.ytimg.com",
        ];
        const SUFFIX_SOCIAL_CDNS: &[&str] = &[
            ".cdninstagram.com",
            ".fbcdn.net",
            ".tiktokcdn.com",
            ".tiktokcdn-us.com",
            ".tiktokcdn-eu.com",
            ".media.tumblr.com",
            ".pinimg.com",
        ];

        let allowed = EXACT_SOCIAL_CDNS.contains(&host.as_str())
            || SUFFIX_SOCIAL_CDNS
                .iter()
                .any(|suffix| host.ends_with(suffix) && host.len() > suffix.len());

        if !allowed {
            return Err(SocialDlError::UnsupportedPlatform(host));
        }

        let canonical = parsed.to_string();
        Ok(ValidatedMediaUrl {
            original: trimmed.to_string(),
            normalized: parsed,
            canonical,
            platform,
        })
    }

    fn match_host_and_path(host: &str, path: &str) -> Option<&'static PlatformDefinition> {
        let lower_host = host.trim_end_matches('.').to_ascii_lowercase();

        // Check YouTube Shorts specifically before generic YouTube
        if (lower_host == "youtube.com"
            || lower_host == "www.youtube.com"
            || lower_host == "m.youtube.com")
            && (path.starts_with("/shorts/") || path == "/shorts")
        {
            return Self::find_by_id("youtube_shorts");
        }

        for platform in PLATFORMS {
            if platform.id == "youtube_shorts" {
                continue;
            }
            if host_matches_platform(&lower_host, platform) {
                return Some(platform);
            }
        }
        None
    }
}

fn host_matches_platform(host: &str, platform: &PlatformDefinition) -> bool {
    for &domain in platform.authorized_domains {
        if host == domain {
            return true;
        }
        if let Some(prefix) = host.strip_suffix(domain)
            && let Some(sub) = prefix.strip_suffix('.')
            && !sub.is_empty()
        {
            if platform.authorized_subdomains.contains(&sub) {
                return true;
            }
            if platform.allow_artist_subdomains
                && !sub.contains('.')
                && sub.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            {
                return true;
            }
        }
    }
    false
}

/// Strips known social tracking query parameters while preserving media identifiers.
fn canonicalize_url(url: &Url, platform_id: &str) -> String {
    const TRACKING_PARAMS: &[&str] = &[
        "si",
        "igsh",
        "igshid",
        "fbclid",
        "gclid",
        "feature",
        "pp",
        "ref",
        "ref_src",
        "ref_url",
        "s",
        "spm_id_from",
        "vd_source",
        "is_from_webapp",
        "sender_device",
        "web_id",
        "_r",
        "_t",
    ];

    let mut clean = url.clone();
    clean.set_fragment(None);

    // Normalize twitter.com -> x.com canonical representation? Keep original domain to avoid breaking extractors,
    // just strip tracking params safely.
    let pairs: Vec<(String, String)> = url
        .query_pairs()
        .filter(|(k, _)| {
            let key = k.to_ascii_lowercase();
            if key.starts_with("utm_") {
                return false;
            }
            if platform_id == "x_twitter" && key == "t" {
                return false;
            }
            !TRACKING_PARAMS.contains(&key.as_str())
        })
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();

    if pairs.is_empty() {
        clean.set_query(None);
    } else {
        let mut qp = clean.query_pairs_mut();
        qp.clear();
        for (k, v) in pairs {
            qp.append_pair(&k, &v);
        }
        drop(qp);
    }

    clean.to_string()
}
