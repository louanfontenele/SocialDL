pub mod config;
pub mod error;
pub mod models;
pub mod platforms;
pub mod security;
pub mod storage;

#[cfg(test)]
mod tests {
    use crate::platforms::PlatformRegistry;
    use crate::security::{
        ensure_loopback_bind, is_global_unicast_ip, resolve_safe_output_path,
        sanitize_filename_component, validate_host_header,
    };
    use crate::storage::Storage;
    use std::collections::HashMap;
    use std::net::{IpAddr, SocketAddr};

    #[test]
    fn test_platform_url_validation_and_canonicalization() {
        let valid = PlatformRegistry::validate_url(
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ&si=tracking123&utm_source=share",
        )
        .expect("YouTube URL must validate");
        assert_eq!(valid.platform.id, "youtube");
        assert_eq!(
            valid.canonical,
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ"
        );

        let shorts = PlatformRegistry::validate_url(
            "https://www.youtube.com/shorts/abc123XYZ?feature=share",
        )
        .expect("Shorts URL must validate");
        assert_eq!(shorts.platform.id, "youtube_shorts");
        assert_eq!(shorts.canonical, "https://www.youtube.com/shorts/abc123XYZ");

        let bandcamp =
            PlatformRegistry::validate_url("https://artistname.bandcamp.com/track/song-1")
                .expect("Artist Bandcamp subdomain should validate");
        assert_eq!(bandcamp.platform.id, "bandcamp");
    }

    #[test]
    fn test_ssrf_and_domain_spoofing_blocked() {
        let attacks = [
            "http://127.0.0.1:9847/api/v1/health",
            "https://127.0.0.1/watch?v=1",
            "https://[::1]/watch?v=1",
            "https://192.168.1.1/video.mp4",
            "https://169.254.169.254/latest/meta-data/",
            "https://localhost/watch?v=1",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "https://youtube.com.evil.example/watch?v=1",
            "https://notyoutube.com/watch?v=1",
            "https://user:pass@www.youtube.com/watch?v=1",
            "https://www.youtube.com:8443/watch?v=1",
            "--exec=calc.exe",
            "https://www.youtube.com/watch?v=1\n--exec=whoami",
        ];

        for attack in attacks {
            assert!(
                PlatformRegistry::validate_url(attack).is_err(),
                "Attack URL should have been rejected: {attack}"
            );
        }
    }

    #[test]
    fn test_ip_ssrf_classification() {
        assert!(!is_global_unicast_ip(
            &"127.0.0.1".parse::<IpAddr>().unwrap()
        ));
        assert!(!is_global_unicast_ip(
            &"10.0.0.5".parse::<IpAddr>().unwrap()
        ));
        assert!(!is_global_unicast_ip(
            &"192.168.0.1".parse::<IpAddr>().unwrap()
        ));
        assert!(!is_global_unicast_ip(
            &"169.254.169.254".parse::<IpAddr>().unwrap()
        ));
        assert!(!is_global_unicast_ip(
            &"100.64.0.1".parse::<IpAddr>().unwrap()
        ));
        assert!(!is_global_unicast_ip(&"::1".parse::<IpAddr>().unwrap()));
        for address in [
            "::ffff:127.0.0.1",
            "::ffff:192.168.1.1",
            "2001:db8::1",
            "198.18.0.1",
            "240.0.0.1",
        ] {
            assert!(!is_global_unicast_ip(&address.parse::<IpAddr>().unwrap()));
        }
        assert!(!is_global_unicast_ip(&"fe80::1".parse::<IpAddr>().unwrap()));
        assert!(is_global_unicast_ip(&"8.8.8.8".parse::<IpAddr>().unwrap()));
        assert!(is_global_unicast_ip(
            &"100.1.1.1".parse::<IpAddr>().unwrap()
        ));
    }

    #[test]
    fn test_loopback_and_dns_rebinding_guards() {
        assert!(ensure_loopback_bind(&"127.0.0.1:9847".parse::<SocketAddr>().unwrap()).is_ok());
        assert!(ensure_loopback_bind(&"[::1]:9847".parse::<SocketAddr>().unwrap()).is_ok());
        assert!(ensure_loopback_bind(&"0.0.0.0:9847".parse::<SocketAddr>().unwrap()).is_err());
        assert!(ensure_loopback_bind(&"192.168.1.10:9847".parse::<SocketAddr>().unwrap()).is_err());

        assert!(validate_host_header("127.0.0.1:9847", 9847).is_ok());
        assert!(validate_host_header("[::1]:9847", 9847).is_ok());
        assert!(validate_host_header("evil-rebind.com:9847", 9847).is_err());
        assert!(validate_host_header("127.0.0.1:9999", 9847).is_err());
    }

    #[test]
    fn test_filename_sanitization_and_path_traversal_defense() {
        assert_eq!(sanitize_filename_component("CON", 50), "_CON");
        assert_eq!(sanitize_filename_component("NUL.mp4", 50), "_NUL.mp4");
        assert_eq!(
            sanitize_filename_component("../../../etc/passwd", 50),
            "_.._.._etc_passwd"
        );
        assert_eq!(
            sanitize_filename_component("--exec=rm -rf /", 50),
            "exec=rm -rf _"
        );
        assert_eq!(
            sanitize_filename_component("Vídeo Incrível: Parte 1? *HD*", 80),
            "Vídeo Incrível_ Parte 1_ _HD_"
        );

        let tmp = tempfile::tempdir().expect("tempdir");
        let mut vars = HashMap::new();
        vars.insert("platform", "../../Evil".to_string());
        vars.insert("author", "CON".to_string());
        vars.insert("title", "..\\..\\secret".to_string());
        vars.insert("id", "12345".to_string());

        let safe = resolve_safe_output_path(
            tmp.path(),
            "{platform}/{author}",
            "{title} [{id}].mp4",
            &vars,
        )
        .expect("Safe substitution should stay inside base_dir");
        assert!(safe.starts_with(tmp.path()));

        // Direct template traversal must fail outright
        assert!(resolve_safe_output_path(tmp.path(), "../outside", "{title}.mp4", &vars).is_err());
        assert!(
            resolve_safe_output_path(tmp.path(), "{platform}", "../{title}.mp4", &vars).is_err()
        );
    }

    #[test]
    fn test_pairing_token_lifecycle_and_revocation() {
        let storage = Storage::open_in_memory().expect("in-memory sqlite");
        let issued = storage.issue_pairing_code(300).expect("issue code");

        let (token, client) = storage
            .redeem_pairing_code(&issued.code, "Violentmonkey Test", Some("Firefox"))
            .expect("first redeem succeeds");

        // Second redemption of same code must fail
        assert!(
            storage
                .redeem_pairing_code(&issued.code, "Replay Attack", None)
                .is_err()
        );

        // Token validation succeeds
        let verified = storage
            .validate_api_token(&token)
            .expect("token must validate");
        assert_eq!(verified.id, client.id);

        // Rotate token invalidates previous token
        let rotated = storage.rotate_api_token(&client.id).expect("rotate token");
        assert!(storage.validate_api_token(&token).is_err());
        assert!(storage.validate_api_token(&rotated).is_ok());

        // Revocation invalidates rotated token
        storage.revoke_client(&client.id).expect("revoke");
        assert!(storage.validate_api_token(&rotated).is_err());
    }
}
