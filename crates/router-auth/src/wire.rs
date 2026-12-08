use crate::{AuthError, Result, AUTH_PROTOCOL_VERSION, ORIGIN};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

#[derive(Clone, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Member {
    pub user_id: String,
    pub username: String,
    pub organization_id: String,
}

// Deliberately no Debug implementation: this is native private storage only.
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Session {
    pub version: String,
    pub access_token: Zeroizing<String>,
    pub refresh_token: Zeroizing<String>,
    pub access_expires_at: i64,
    pub refresh_expires_at: i64,
    pub audience: String,
    pub session_id: String,
    pub policy_epoch: i64,
    pub user_id: String,
    pub username: String,
    pub organization_id: String,
}
impl Session {
    pub fn validate(&self) -> Result<()> {
        if self.version != AUTH_PROTOCOL_VERSION
            || self.audience != ORIGIN
            || !valid_token(&self.access_token)
            || !valid_token(&self.refresh_token)
            || !valid_token(&self.session_id)
            || self.access_token == self.refresh_token
            || self.policy_epoch <= 0
            || self.access_expires_at <= 0
            || self.refresh_expires_at < self.access_expires_at
            || !identifier(&self.user_id)
            || !identifier(&self.organization_id)
            || self.username.is_empty()
            || self.username.len() > 256
            || self.username.chars().any(char::is_control)
        {
            return Err(AuthError::InvalidState);
        }
        Ok(())
    }
    pub fn member(&self) -> Member {
        Member {
            user_id: self.user_id.clone(),
            username: self.username.clone(),
            organization_id: self.organization_id.clone(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NativeStarted {
    pub version: String,
    pub transaction: String,
    pub verification_uri: String,
    pub short_code: String,
    pub expires_in: i64,
    pub interval: i64,
}
impl NativeStarted {
    pub(crate) fn validate(&self) -> Result<()> {
        if self.version != AUTH_PROTOCOL_VERSION
            || !valid_token(&self.transaction)
            || self.verification_uri
                != format!(
                    "{ORIGIN}/auth/native/verify?transaction={}",
                    self.transaction
                )
            || self.expires_in != 600
            || self.interval != 5
            || self.short_code.len() != 9
            || self.short_code.as_bytes()[4] != b'-'
            || self
                .short_code
                .bytes()
                .any(|c| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'-' || c == b'_'))
        {
            return Err(AuthError::Unavailable);
        }
        Ok(())
    }
}

#[derive(Serialize)]
pub(crate) struct NativeStart<'a> {
    pub version: &'a str,
    pub device_kind: &'a str,
    pub device_label: &'a str,
    pub challenge: String,
    pub challenge_method: &'a str,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct NativeResult {
    pub status: String,
    #[serde(default)]
    pub interval: i64,
    pub session: Option<Session>,
}

pub(crate) fn valid_token(value: &str) -> bool {
    value.len() == 43
        && URL_SAFE_NO_PAD
            .decode(value)
            .is_ok_and(|data| data.len() == 32 && URL_SAFE_NO_PAD.encode(data) == value)
}
fn identifier(v: &str) -> bool {
    !v.is_empty()
        && v.len() <= 128
        && v.bytes()
            .enumerate()
            .all(|(i, c)| c.is_ascii_alphanumeric() || i > 0 && matches!(c, b'.' | b'_' | b'-'))
}
