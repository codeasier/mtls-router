// Shared desktop/CLI build policy. HTTPS roots come from the platform at runtime.
pub const ORIGIN: &str = "https://gateway.codeasier.top";

pub fn validate(
    release: bool,
    version: &str,
    deployment: &str,
    protocol: &str,
    requested_origin: Option<&str>,
) {
    assert_eq!(protocol, "4", "unsupported management protocol");
    if let Some(origin) = requested_origin.filter(|v| !v.trim().is_empty()) {
        assert_eq!(origin, ORIGIN, "fixed session gateway origin is required");
    }
    if release {
        assert!(!is_default(version), "release VERSION must be non-default");
        assert!(
            !is_default(deployment),
            "release DEPLOYMENT_ID must be non-default"
        );
    }
}

fn is_default(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "" | "dev" | "unknown"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_build_requires_no_certificate_input() {
        validate(true, "1.2.3", "fixture-deployment", "4", None);
        validate(true, "1.2.3", "fixture-deployment", "4", Some(ORIGIN));
        validate(false, "dev", "dev", "4", None);
    }

    #[test]
    fn release_identity_and_fixed_origin_remain_closed() {
        for (version, deployment, protocol, origin) in [
            ("dev", "fixture", "4", None),
            ("1.2.3", "unknown", "4", None),
            ("1.2.3", " DeV ", "4", None),
            ("1.2.3", "fixture", "3", None),
            ("1.2.3", "fixture", "4", Some("https://relay.codeasier.top")),
            (
                "1.2.3",
                "fixture",
                "4",
                Some("http://gateway.codeasier.top"),
            ),
        ] {
            assert!(std::panic::catch_unwind(|| validate(
                true, version, deployment, protocol, origin
            ))
            .is_err());
        }
    }
}
