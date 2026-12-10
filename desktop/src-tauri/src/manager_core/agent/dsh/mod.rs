//! DeepSeek Harness (dsh) agent target.
//!
//! Rust-only divergence from the frozen Go manager: the Go side has no dsh
//! target, and the shared `model_config` v1 schema is untouched. dsh
//! configuration lives in each selected profile's `cordis.patch.yml` as a
//! `llm-pi-ai` patch entry, with credentials in the harness-level
//! `.credentials.yaml`.

mod config;
mod constants;
mod credentials;
mod patch;
mod text;
mod url;

pub use config::{
    is_managed_route_key, route_for_protocol, DshConfig, DshModel, DshRequest, DshRoute,
    LEGACY_ROUTE_KEYS, MANAGED_ROUTE_KEYS,
};
pub use constants::{
    dsh_max_files, is_catalog_provider_id, is_supported_modality, is_supported_protocol,
    valid_credential_ref, valid_model_id, valid_model_name, valid_profile_name, valid_route_key,
    CATALOG_PROVIDER_IDS, CREDENTIALS_FILE, ENTRY_ID, ENTRY_NAME, HOME_PATCH_FILE, MAX_MODELS,
    MAX_MODEL_ID_BYTES, MAX_MODEL_NAME_BYTES, MAX_PROFILES, MAX_PROFILE_NAME_BYTES, MAX_REF_BYTES,
    MAX_ROUTE_KEY_BYTES, MAX_SELECTED_PROFILES, MAX_TOKENS, MODALITIES, PROFILES_DIR,
    PROFILE_MANIFEST_FILE, PROFILE_PATCH_FILE, SUPPORTED_PROTOCOLS,
};
pub use credentials::{has_ref, ref_names, remove_ref, upsert_ref};
pub use patch::{
    entry_overrides, has_route, remove_route, route_keys, upsert_route, validate_document,
};
pub use text::DshEditError;
pub use url::{base_url_for, base_url_shape, valid_dsh_base_url, BaseUrlShape};
