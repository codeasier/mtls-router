//! Protocol to baseURL derivation for dsh routes.
//!
//! The installed SDKs append a fixed path to the configured baseURL:
//! `openai` appends `/chat/completions` and `/responses`, `@anthropic-ai/sdk`
//! appends `/v1/messages`, and pi-ai's Gemini adapter requires the baseURL to
//! already carry the API version.

use super::constants::is_supported_protocol;
use crate::manager_core::agent::url::{valid_api_value, valid_router_base_url};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BaseUrlShape {
    Origin,
    VersionOne,
    VersionOneBeta,
}

pub fn base_url_shape(api: &str) -> Option<BaseUrlShape> {
    match api {
        "openai-completions" | "openai-responses" => Some(BaseUrlShape::VersionOne),
        "anthropic-messages" => Some(BaseUrlShape::Origin),
        "google-generative-ai" => Some(BaseUrlShape::VersionOneBeta),
        _ => None,
    }
}

pub fn base_url_for(router_base_url: &str, api: &str) -> Result<String, ()> {
    if !is_supported_protocol(api) {
        return Err(());
    }
    let shape = base_url_shape(api).ok_or(())?;
    let origin = router_base_url.trim_end_matches('/');
    let derived = match shape {
        BaseUrlShape::Origin => origin.to_owned(),
        BaseUrlShape::VersionOne => format!("{origin}/v1"),
        BaseUrlShape::VersionOneBeta => format!("{origin}/v1beta"),
    };
    if valid_dsh_base_url(&derived) {
        Ok(derived)
    } else {
        Err(())
    }
}

pub fn valid_dsh_base_url(value: &str) -> bool {
    if valid_router_base_url(value) || valid_api_value(value) {
        return true;
    }
    let Some(origin) = value.strip_suffix("/v1beta") else {
        return false;
    };
    !origin.is_empty() && valid_router_base_url(origin)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derives_base_url_per_protocol() {
        let router = "http://127.0.0.1:19099";
        assert_eq!(
            base_url_for(router, "openai-completions").unwrap(),
            "http://127.0.0.1:19099/v1"
        );
        assert_eq!(
            base_url_for(router, "openai-responses").unwrap(),
            "http://127.0.0.1:19099/v1"
        );
        assert_eq!(
            base_url_for(router, "anthropic-messages").unwrap(),
            "http://127.0.0.1:19099"
        );
        assert_eq!(
            base_url_for(router, "google-generative-ai").unwrap(),
            "http://127.0.0.1:19099/v1beta"
        );
        assert_eq!(
            base_url_for("http://127.0.0.1:19099/", "anthropic-messages").unwrap(),
            "http://127.0.0.1:19099"
        );
    }

    #[test]
    fn rejects_unsupported_protocols_and_hosts() {
        assert!(base_url_for("http://127.0.0.1:19099", "google-generate-content").is_err());
        assert!(base_url_for("http://localhost:19099", "openai-responses").is_err());
        assert!(base_url_for("https://127.0.0.1:19099", "openai-responses").is_err());
        assert!(base_url_for("http://127.0.0.1:19099/v1", "openai-responses").is_err());
        assert!(base_url_for("http://10.0.0.1:19099", "openai-responses").is_err());
    }

    #[test]
    fn accepts_only_known_shapes() {
        assert!(valid_dsh_base_url("http://127.0.0.1:19099"));
        assert!(valid_dsh_base_url("http://127.0.0.1:19099/v1"));
        assert!(valid_dsh_base_url("http://127.0.0.1:19099/v1beta"));
        assert!(valid_dsh_base_url("http://[::1]:19099/v1beta"));
        assert!(!valid_dsh_base_url("http://127.0.0.1:19099/v1beta/v1"));
        assert!(!valid_dsh_base_url("http://127.0.0.1:19099/v2"));
        assert!(!valid_dsh_base_url("/v1beta"));
        assert!(!valid_dsh_base_url("http://localhost:19099/v1beta"));
    }
}
