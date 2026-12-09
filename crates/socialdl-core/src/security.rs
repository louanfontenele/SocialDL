use crate::error::SocialDlError;
use rand::RngCore;
use rand::rngs::OsRng;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::path::{Component, Path, PathBuf};

const PAIRING_ALPHABET: &[u8] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";

const WINDOWS_RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Verifies that a socket bind address is strictly a loopback interface.
pub fn ensure_loopback_bind(addr: &SocketAddr) -> Result<(), SocialDlError> {
    if !addr.ip().is_loopback() {
        return Err(SocialDlError::SecurityViolation(format!(
            "Refusing to bind Local Bridge to non-loopback address '{}'. Only 127.0.0.1 or ::1 are permitted.",
            addr.ip()
        )));
    }
    Ok(())
}

/// Validates an IP address against private/loopback/link-local/unspecified ranges for SSRF defense
/// when making direct outbound CDN requests.
pub fn is_global_unicast_ip(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            !v4.is_loopback()
                && !v4.is_private()
                && !v4.is_link_local()
                && !v4.is_broadcast()
                && !v4.is_documentation()
                && !v4.is_unspecified()
                && !v4.is_multicast()
                && v4.octets()[0] != 0
                && v4.octets()[0] < 240
                && !(v4.octets()[0] == 198 && (18..=19).contains(&v4.octets()[1]))
                && !(v4.octets()[0] == 100 && (v4.octets()[1] & 0b1100_0000) == 0b0100_0000)
        }
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_global_unicast_ip(&IpAddr::V4(v4));
            }
            (v6.segments()[0] & 0xe000) == 0x2000
                && !(v6.segments()[0] == 0x2001 && v6.segments()[1] == 0x0db8)
                && !v6.is_loopback()
                && !v6.is_unspecified()
                && !v6.is_multicast()
                && (v6.segments()[0] & 0xfe00) != 0xfc00 // Unique local (fc00::/7)
                && (v6.segments()[0] & 0xffc0) != 0xfe80 // Link-local (fe80::/10)
        }
    }
}

/// Validates the HTTP `Host` header to defeat DNS rebinding attacks against localhost.
pub fn validate_host_header(host_header: &str, expected_port: u16) -> Result<(), SocialDlError> {
    let h = host_header.trim().to_ascii_lowercase();
    let allowed = [
        format!("127.0.0.1:{expected_port}"),
        format!("localhost:{expected_port}"),
        format!("[::1]:{expected_port}"),
        "127.0.0.1".to_string(),
        "localhost".to_string(),
        "[::1]".to_string(),
    ];
    if allowed.iter().any(|candidate| candidate == &h) {
        Ok(())
    } else {
        Err(SocialDlError::SecurityViolation(format!(
            "Rejected unexpected Host header '{host_header}' (DNS rebinding protection)"
        )))
    }
}

/// Generates an unambiguous 8-character human-typable pairing code (`XXXX-XXXX`) using OS CSPRNG.
pub fn generate_pairing_code() -> String {
    let mut bytes = [0u8; 8];
    OsRng.fill_bytes(&mut bytes);
    let mut out = String::with_capacity(9);
    for (idx, b) in bytes.iter().enumerate() {
        if idx == 4 {
            out.push('-');
        }
        let ch = PAIRING_ALPHABET[(*b as usize) % PAIRING_ALPHABET.len()] as char;
        out.push(ch);
    }
    out
}

/// Generates a 256-bit cryptographically secure API bearer token (`sdl_<64-hex>`).
pub fn generate_api_token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    format!("sdl_{}", hex::encode(bytes))
}

/// Computes SHA-256 hex digest of a secret token or pairing code so raw secrets are never persisted.
pub fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hex::encode(hasher.finalize())
}

/// Constant-time string equality comparison for hexadecimal digests.
pub fn constant_time_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (ba, bb) in a.bytes().zip(b.bytes()) {
        diff |= ba ^ bb;
    }
    diff == 0
}

/// Sanitizes a single path segment (filename stem, author name, title, etc.) safely across
/// Windows, Linux, and macOS while preserving readable Unicode characters and accents.
pub fn sanitize_filename_component(raw: &str, max_chars: usize) -> String {
    let mut cleaned = String::with_capacity(raw.len().min(max_chars));

    for ch in raw.chars() {
        if ch.is_control() || ch == '\0' {
            continue;
        }
        match ch {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => cleaned.push('_'),
            _ => cleaned.push(ch),
        }
    }

    // Collapse consecutive whitespace and trim dangerous leading/trailing characters ('.', ' ', '-')
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = collapsed
        .trim_matches(|c: char| c == '.' || c == ' ')
        .trim_start_matches('-');

    let mut truncated: String = trimmed.chars().take(max_chars.max(1)).collect();
    // Re-trim trailing dots/spaces after truncation (Windows silently strips trailing dots/spaces)
    while truncated.ends_with('.') || truncated.ends_with(' ') {
        truncated.pop();
    }

    if truncated.is_empty() {
        truncated = "untitled".to_string();
    }

    // Check Windows reserved device names (with or without extensions, e.g. "CON" or "CON.txt")
    let stem_upper = truncated
        .split('.')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    if WINDOWS_RESERVED_NAMES.contains(&stem_upper.as_str()) {
        truncated = format!("_{truncated}");
    }

    truncated
}

/// Renders a relative directory + filename template safely within `base_dir`, preventing any path traversal.
/// Supported placeholders: `{platform}`, `{author}`, `{title}`, `{id}`, `{date}`, `{resolution}`, `{ext}`, `{media_type}`, `{index}`.
pub fn resolve_safe_output_path(
    base_dir: &Path,
    subdir_template: &str,
    filename_template: &str,
    vars: &HashMap<&str, String>,
) -> Result<PathBuf, SocialDlError> {
    if !base_dir.is_absolute() {
        return Err(SocialDlError::SecurityViolation(
            "Download base directory must be an absolute path".into(),
        ));
    }

    let mut target = base_dir.to_path_buf();

    if !subdir_template.trim().is_empty() {
        for raw_segment in subdir_template.split(['/', '\\']) {
            let seg_trimmed = raw_segment.trim();
            if seg_trimmed.is_empty() {
                continue;
            }
            if seg_trimmed == "." || seg_trimmed == ".." {
                return Err(SocialDlError::SecurityViolation(
                    "Relative parent directory traversal ('..') is forbidden in templates".into(),
                ));
            }
            let substituted = substitute_template(seg_trimmed, vars, 64);
            let safe_seg = sanitize_filename_component(&substituted, 64);
            target.push(safe_seg);
        }
    }

    let raw_filename = substitute_template(filename_template, vars, 120);
    // Reject if raw filename template contained explicit traversal tokens
    if filename_template.contains("..")
        || filename_template.contains('/')
        || filename_template.contains('\\')
    {
        return Err(SocialDlError::SecurityViolation(
            "Filename template must not contain path separators or '..'".into(),
        ));
    }
    let safe_filename = sanitize_filename_component(&raw_filename, 180);
    target.push(safe_filename);

    ensure_path_within_base(base_dir, &target)?;
    Ok(decollide_path(&target))
}

fn substitute_template(
    template: &str,
    vars: &HashMap<&str, String>,
    max_var_chars: usize,
) -> String {
    let mut result = template.to_string();
    let keys = [
        "platform",
        "author",
        "title",
        "id",
        "date",
        "resolution",
        "ext",
        "media_type",
        "index",
    ];
    for key in keys {
        let placeholder = format!("{{{key}}}");
        if result.contains(&placeholder) {
            let raw_val = vars
                .get(key)
                .map(|s| s.as_str())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("unknown");
            let safe_val = sanitize_filename_component(raw_val, max_var_chars);
            result = result.replace(&placeholder, &safe_val);
        }
    }
    result
}

/// Verifies lexically and via canonicalized existing ancestors that `candidate` stays inside `base_dir`
/// and does not traverse outside via `..` or symlinks.
pub fn ensure_path_within_base(base_dir: &Path, candidate: &Path) -> Result<(), SocialDlError> {
    for comp in candidate.components() {
        if matches!(comp, Component::ParentDir) {
            return Err(SocialDlError::SecurityViolation(
                "Parent directory traversal detected in output path".into(),
            ));
        }
    }

    if !candidate.starts_with(base_dir) {
        return Err(SocialDlError::SecurityViolation(
            "Resolved output path escapes authorized download directory".into(),
        ));
    }

    if base_dir.exists() {
        let canon_base = std::fs::canonicalize(base_dir)?;
        // Walk up candidate until we find an existing ancestor directory to check symlink escape
        let mut ancestor = candidate.to_path_buf();
        while !ancestor.exists() {
            if !ancestor.pop() {
                break;
            }
        }
        if ancestor.exists() {
            let canon_ancestor = std::fs::canonicalize(&ancestor)?;
            if !canon_ancestor.starts_with(&canon_base) {
                return Err(SocialDlError::SecurityViolation(
                    "Symlink traversal outside download directory blocked".into(),
                ));
            }
        }
    }

    Ok(())
}

/// Avoids overwriting existing user files by appending ` (1)`, ` (2)`, etc.
pub fn decollide_path(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("download");
    let ext = path.extension().and_then(|e| e.to_str());

    for n in 1..10_000 {
        let candidate_name = match ext {
            Some(e) => format!("{stem} ({n}).{e}"),
            None => format!("{stem} ({n})"),
        };
        let candidate = parent.join(candidate_name);
        if !candidate.exists() {
            return candidate;
        }
    }
    path.to_path_buf()
}
