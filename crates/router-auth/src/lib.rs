//! Native application-layer sessions. Model keys and WebView access stay outside.
mod client;
mod store;
pub mod wire;

pub use client::{AccessGrant, AuthSummary, NativeClient};
pub use store::AuthStore;

pub const ORIGIN: &str = "https://gateway.codeasier.top";
pub const AUTH_PROTOCOL_VERSION: &str = "1";

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum AuthError {
    Storage,
    InvalidState,
    Busy,
    Conflict,
    Unavailable,
    LoginRequired,
    SessionExpired,
    ClockSkew,
    MembershipRequired,
    LoginExpired,
    LoginCancelled,
    LoginDenied,
    SlowDown,
}
impl AuthError {
    pub fn code(self) -> &'static str {
        match self {
            Self::Storage => "AUTH_STORAGE_UNAVAILABLE",
            Self::InvalidState => "AUTH_STATE_INVALID",
            Self::Busy => "AUTH_BUSY",
            Self::Conflict => "AUTH_OPERATION_CONFLICT",
            Self::Unavailable => "AUTH_UNAVAILABLE",
            Self::LoginRequired => "ROUTER_LOGIN_REQUIRED",
            Self::SessionExpired => "ROUTER_SESSION_EXPIRED",
            Self::ClockSkew => "AUTH_CLOCK_SKEW",
            Self::MembershipRequired => "ORG_MEMBERSHIP_REQUIRED",
            Self::LoginExpired => "AUTH_LOGIN_EXPIRED",
            Self::LoginCancelled => "AUTH_LOGIN_CANCELLED",
            Self::LoginDenied => "AUTH_LOGIN_DENIED",
            Self::SlowDown => "AUTH_SLOW_DOWN",
        }
    }
}
impl std::fmt::Display for AuthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.code())
    }
}
impl std::error::Error for AuthError {}
impl From<router_identity::IdentityError> for AuthError {
    fn from(error: router_identity::IdentityError) -> Self {
        match error {
            router_identity::IdentityError::InvalidState => Self::InvalidState,
            router_identity::IdentityError::Busy => Self::Busy,
            _ => Self::Storage,
        }
    }
}
pub type Result<T> = std::result::Result<T, AuthError>;

#[cfg(test)]
mod tests;
