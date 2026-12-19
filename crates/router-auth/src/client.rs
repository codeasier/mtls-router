use crate::{
    store::{AuthStore, Pending, State},
    wire::{NativeResult, NativeStart, NativeStarted, Session},
    AuthError, Result, AUTH_PROTOCOL_VERSION, ORIGIN,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fmt,
    future::Future,
    pin::Pin,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use zeroize::Zeroizing;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Route {
    Start,
    Poll,
    Cancel,
    Refresh,
    Logout,
}
impl Route {
    fn path(self) -> &'static str {
        match self {
            Self::Start => "/auth/native/start",
            Self::Poll => "/auth/native/poll",
            Self::Cancel => "/auth/native/cancel",
            Self::Refresh => "/auth/session/refresh",
            Self::Logout => "/auth/session/logout",
        }
    }
}
pub(crate) struct Reply {
    pub status: u16,
    pub body: Zeroizing<Vec<u8>>,
}
pub(crate) type WireFuture<'a> = Pin<Box<dyn Future<Output = Result<Reply>> + Send + 'a>>;
pub(crate) type RefreshFuture<'a> = Pin<Box<dyn Future<Output = RefreshResult> + Send + 'a>>;
pub(crate) enum RefreshResult {
    Complete(Result<Reply>),
    ConnectFailed,
}
pub(crate) trait WireBackend: Send + Sync {
    fn post(&self, route: Route, body: Zeroizing<Vec<u8>>) -> WireFuture<'_>;

    fn refresh(&self, body: Zeroizing<Vec<u8>>) -> RefreshFuture<'_> {
        Box::pin(async move { RefreshResult::Complete(self.post(Route::Refresh, body).await) })
    }
}
struct Https {
    client: reqwest::Client,
    #[cfg(test)]
    origin: Option<String>,
}
impl Https {
    async fn send(&self, route: Route, body: Zeroizing<Vec<u8>>) -> RefreshResult {
        let origin = ORIGIN;
        #[cfg(test)]
        let origin = self.origin.as_deref().unwrap_or(origin);
        let response = self
            .client
            .post(format!("{origin}{}", route.path()))
            .header("Content-Type", "application/json")
            .body(body.to_vec())
            .send()
            .await;
        let mut response = match response {
            Ok(response) => response,
            Err(error) if error.is_connect() => return RefreshResult::ConnectFailed,
            Err(_) => return RefreshResult::Complete(Err(AuthError::Unavailable)),
        };
        if response.content_length().is_some_and(|n| n > 65536) {
            return RefreshResult::Complete(Err(AuthError::Unavailable));
        }
        let status = response.status().as_u16();
        let mut data = Zeroizing::new(Vec::new());
        loop {
            let chunk = match response.chunk().await {
                Ok(Some(chunk)) => chunk,
                Ok(None) => break,
                Err(_) => return RefreshResult::Complete(Err(AuthError::Unavailable)),
            };
            if data.len() + chunk.len() > 65536 {
                return RefreshResult::Complete(Err(AuthError::Unavailable));
            }
            data.extend_from_slice(&chunk);
        }
        RefreshResult::Complete(Ok(Reply { status, body: data }))
    }
}
impl WireBackend for Https {
    fn post(&self, route: Route, body: Zeroizing<Vec<u8>>) -> WireFuture<'_> {
        Box::pin(async move {
            match self.send(route, body).await {
                RefreshResult::Complete(result) => result,
                RefreshResult::ConnectFailed => Err(AuthError::Unavailable),
            }
        })
    }

    fn refresh(&self, body: Zeroizing<Vec<u8>>) -> RefreshFuture<'_> {
        Box::pin(self.send(Route::Refresh, body))
    }
}

#[derive(Clone)]
pub struct NativeClient {
    store: AuthStore,
    wire: Arc<dyn WireBackend>,
    now: Arc<dyn Fn() -> i64 + Send + Sync>,
}
impl fmt::Debug for NativeClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NativeAuthClient").finish_non_exhaustive()
    }
}
pub struct AccessGrant {
    token: Zeroizing<String>,
    pub generation: u64,
    pub session_id: String,
    pub expires_at: i64,
}
impl AccessGrant {
    pub fn token(&self) -> &str {
        &self.token
    }
}
impl fmt::Debug for AccessGrant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccessGrant")
            .field("generation", &self.generation)
            .field("expires_at", &self.expires_at)
            .finish_non_exhaustive()
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct AuthSummary {
    pub generation: u64,
    pub phase: String,
    pub account: Option<crate::wire::Member>,
    pub access_expires_at: Option<i64>,
    pub refresh_expires_at: Option<i64>,
    pub verification_uri: Option<String>,
    pub short_code: Option<String>,
    pub remote_revocation_pending: bool,
    pub last_error: Option<String>,
}
#[derive(Serialize)]
struct Proof<'a> {
    transaction: &'a str,
    verifier: &'a str,
}
#[derive(Serialize)]
struct Refresh<'a> {
    refresh_token: &'a str,
}
fn encode(v: &impl Serialize) -> Result<Zeroizing<Vec<u8>>> {
    serde_json::to_vec(v)
        .map(Zeroizing::new)
        .map_err(|_| AuthError::InvalidState)
}
fn parse<T: DeserializeOwned>(reply: Reply, status: u16) -> Result<T> {
    if reply.status != status {
        return Err(remote_error(&reply));
    }
    serde_json::from_slice(&reply.body).map_err(|_| AuthError::Unavailable)
}
fn remote_error(reply: &Reply) -> AuthError {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Failure {
        code: String,
        error: String,
    }
    let Ok(v) = serde_json::from_slice::<Failure>(&reply.body) else {
        return AuthError::Unavailable;
    };
    if v.error.len() > 128 {
        return AuthError::Unavailable;
    }
    match (reply.status, v.code.as_str()) {
        (401, "ROUTER_LOGIN_REQUIRED") => AuthError::LoginRequired,
        (401, "ROUTER_SESSION_EXPIRED") => AuthError::SessionExpired,
        (403, "ORG_MEMBERSHIP_REQUIRED") => AuthError::MembershipRequired,
        (400, "AUTH_LOGIN_EXPIRED") => AuthError::LoginExpired,
        (400, "AUTH_LOGIN_CANCELLED") => AuthError::LoginCancelled,
        (400, "AUTH_LOGIN_DENIED") => AuthError::LoginDenied,
        (429, "AUTH_SLOW_DOWN") => AuthError::SlowDown,
        _ => AuthError::Unavailable,
    }
}
fn token() -> Result<Zeroizing<String>> {
    let mut data = Zeroizing::new([0u8; 32]);
    SystemRandom::new()
        .fill(data.as_mut())
        .map_err(|_| AuthError::Unavailable)?;
    Ok(Zeroizing::new(URL_SAFE_NO_PAD.encode(data.as_ref())))
}
fn is_pending(state: &State, generation: u64, pending: &Pending) -> bool {
    state.generation == generation
        && state.pending.as_ref().is_some_and(|p| {
            p.verifier == pending.verifier
                && p.started.as_ref().map(|s| &s.transaction)
                    == pending.started.as_ref().map(|s| &s.transaction)
        })
}
fn is_active(state: &State, generation: u64, session: &Session) -> bool {
    state.generation == generation
        && state.active.as_ref().is_some_and(|s| {
            s.session_id == session.session_id && s.refresh_token == session.refresh_token
        })
}
const CLOCK_SKEW_SECONDS: i64 = 90;
// Leave two maintenance ticks even when the local clock is slow.
const REFRESH_LEAD_SECONDS: i64 = CLOCK_SKEW_SECONDS + 30;

fn validate_reply(session: &Session, now: i64) -> Result<()> {
    session.validate().map_err(|_| AuthError::Unavailable)?;
    if session.access_expires_at <= now
        || session.access_expires_at > now.saturating_add(600 + CLOCK_SKEW_SECONDS)
        || session.refresh_expires_at > now.saturating_add(2592000 + CLOCK_SKEW_SECONDS)
    {
        return Err(AuthError::ClockSkew);
    }
    Ok(())
}

impl NativeClient {
    pub fn new(store: AuthStore) -> Result<Self> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        // Use the normal platform server verifier, without client identity or a
        // deployment-specific CA. Redirects and implicit retries are forbidden.
        let client = reqwest::Client::builder()
            .tls_backend_rustls()
            .https_only(true)
            .no_proxy()
            .http1_only()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(20))
            .pool_max_idle_per_host(0)
            .build()
            .map_err(|_| AuthError::Unavailable)?;
        Ok(Self {
            store,
            wire: Arc::new(Https {
                client,
                #[cfg(test)]
                origin: None,
            }),
            now: Arc::new(|| {
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .ok()
                    .and_then(|d| i64::try_from(d.as_secs()).ok())
                    .unwrap_or(0)
            }),
        })
    }

    #[cfg(test)]
    pub(crate) fn https_fixture(
        store: AuthStore,
        roots: &str,
        address: std::net::SocketAddr,
    ) -> Self {
        assert!(address.ip().is_loopback());
        let _ = rustls::crypto::ring::default_provider().install_default();
        let client = reqwest::Client::builder()
            .tls_backend_rustls()
            .https_only(true)
            .no_proxy()
            .http1_only()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(20))
            .pool_max_idle_per_host(0)
            .tls_certs_only(reqwest::Certificate::from_pem_bundle(roots.as_bytes()).unwrap())
            .resolve("gateway.codeasier.top", address)
            .build()
            .unwrap();
        Self {
            store,
            wire: Arc::new(Https {
                client,
                origin: Some(format!("{ORIGIN}:{}", address.port())),
            }),
            now: Arc::new(|| {
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_secs() as i64
            }),
        }
    }
    #[cfg(test)]
    pub(crate) fn with_wire(
        store: AuthStore,
        wire: Arc<dyn WireBackend>,
        now: Arc<dyn Fn() -> i64 + Send + Sync>,
    ) -> Self {
        Self { store, wire, now }
    }
    pub fn store(&self) -> &AuthStore {
        &self.store
    }
    pub async fn summary(&self) -> Result<AuthSummary> {
        Ok(self.summarize(&self.store.read().await?))
    }
    fn summarize(&self, state: &State) -> AuthSummary {
        let now = (self.now)();
        let live = state
            .active
            .as_ref()
            .filter(|s| s.refresh_expires_at > now && !state.refreshing);
        let cleanup = !state.revocations.is_empty() || !state.cancellations.is_empty();
        let phase = if state.refreshing {
            "refreshing"
        } else if state.pending.is_some() {
            if state
                .pending
                .as_ref()
                .is_some_and(|p| p.created_at.saturating_add(600) <= now)
            {
                "login_expired"
            } else if state.last_error == Some(AuthError::Unavailable) {
                "unavailable"
            } else {
                "login_pending"
            }
        } else if live.is_some() {
            if state.last_error == Some(AuthError::Unavailable) {
                "unavailable"
            } else {
                "authenticated"
            }
        } else if state.last_error == Some(AuthError::MembershipRequired) {
            "membership_required"
        } else if state.refreshing || state.active.is_some() || state.last_error.is_some() {
            "needs_login"
        } else if cleanup {
            "logout_pending"
        } else {
            "logged_out"
        };
        let started = state.pending.as_ref().and_then(|p| p.started.as_ref());
        AuthSummary {
            generation: state.generation,
            phase: phase.into(),
            account: live
                .or_else(|| state.active.as_ref().filter(|_| state.refreshing))
                .map(Session::member),
            access_expires_at: live.map(|s| s.access_expires_at),
            refresh_expires_at: live.map(|s| s.refresh_expires_at),
            verification_uri: started.map(|s| s.verification_uri.clone()),
            short_code: started.map(|s| s.short_code.clone()),
            remote_revocation_pending: cleanup,
            last_error: state.last_error.map(|e| e.code().into()),
        }
    }
    pub async fn begin(&self, kind: &str, label: &str) -> Result<AuthSummary> {
        if !matches!(kind, "cli" | "desktop")
            || label.is_empty()
            || label.len() > 128
            || label.chars().any(char::is_control)
        {
            return Err(AuthError::InvalidState);
        }
        let _operation = self.store.operation_lock("login.lock").await?;
        let now = (self.now)();
        if now <= 0 {
            return Err(AuthError::Unavailable);
        }
        let pending = Pending {
            verifier: token()?,
            kind: kind.into(),
            label: label.into(),
            created_at: now,
            next_poll: 0,
            started: None,
            redeeming: false,
        };
        let saved = pending.clone();
        let generation = self
            .store
            .change(move |state| {
                state.reserve_operation(now)?;
                state.disable()?;
                state.pending = Some(saved);
                state.last_error = None;
                Ok(state.generation)
            })
            .await?;
        let request = NativeStart {
            version: AUTH_PROTOCOL_VERSION,
            device_kind: &pending.kind,
            device_label: &pending.label,
            challenge: URL_SAFE_NO_PAD.encode(Sha256::digest(pending.verifier.as_bytes())),
            challenge_method: "S256",
        };
        let result = self
            .wire
            .post(Route::Start, encode(&request)?)
            .await
            .and_then(|r| parse::<NativeStarted>(r, 201))
            .and_then(|r| {
                r.validate()?;
                Ok(r)
            });
        let started = match result {
            Ok(v) => v,
            Err(error) => {
                let p = pending.clone();
                self.store
                    .change(move |s| {
                        if is_pending(s, generation, &p) {
                            s.last_error = Some(error);
                        }
                        Ok(())
                    })
                    .await?;
                return Err(error);
            }
        };
        let mut returned = pending.clone();
        returned.started = Some(started.clone());
        let saved_pending = pending.clone();
        let accepted = self
            .store
            .change(move |s| {
                if !is_pending(s, generation, &saved_pending) {
                    s.cancel(&returned)?;
                    return Ok(false);
                }
                s.pending.as_mut().ok_or(AuthError::Conflict)?.started = Some(started);
                Ok(true)
            })
            .await?;
        if !accepted {
            return Err(AuthError::Conflict);
        }
        self.summary().await
    }
    pub async fn poll(&self) -> Result<AuthSummary> {
        let _operation = self.store.operation_lock("login.lock").await?;
        let now = (self.now)();
        let snapshot = self.store.read().await?;
        let pending = snapshot.pending.ok_or(AuthError::LoginRequired)?;
        let started = pending.started.clone().ok_or(AuthError::Unavailable)?;
        if pending.redeeming || now >= pending.created_at.saturating_add(600) {
            let error = if pending.redeeming {
                AuthError::LoginRequired
            } else {
                AuthError::LoginExpired
            };
            self.abort_login(snapshot.generation, pending, None, error)
                .await?;
            return Err(error);
        }
        if now < pending.next_poll {
            return Err(AuthError::SlowDown);
        }
        let generation = snapshot.generation;
        let saved = pending.clone();
        self.store
            .change(move |s| {
                s.reserve_operation(now)?;
                if !is_pending(s, generation, &saved) {
                    return Err(AuthError::Conflict);
                }
                let p = s.pending.as_mut().ok_or(AuthError::Conflict)?;
                p.redeeming = true;
                p.next_poll = now.saturating_add(5);
                Ok(())
            })
            .await?;
        let request = Proof {
            transaction: &started.transaction,
            verifier: &pending.verifier,
        };
        let result = self
            .wire
            .post(Route::Poll, encode(&request)?)
            .await
            .and_then(|r| parse::<NativeResult>(r, 200));
        let result = match result {
            Ok(v) => v,
            Err(AuthError::SlowDown) => {
                let p = pending.clone();
                self.store
                    .change(move |s| {
                        if is_pending(s, generation, &p) {
                            s.pending.as_mut().ok_or(AuthError::Conflict)?.redeeming = false;
                        }
                        Ok(())
                    })
                    .await?;
                return Err(AuthError::SlowDown);
            }
            Err(error) => {
                self.abort_login(generation, pending, None, error).await?;
                return Err(error);
            }
        };
        if result.status == "pending" && result.interval == 5 && result.session.is_none() {
            let accepted = self
                .store
                .change(move |s| {
                    if !is_pending(s, generation, &pending) {
                        return Ok(false);
                    }
                    s.pending.as_mut().ok_or(AuthError::Conflict)?.redeeming = false;
                    s.last_error = None;
                    Ok(true)
                })
                .await?;
            if !accepted {
                return Err(AuthError::Conflict);
            }
            return self.summary().await;
        }
        let session = match result.session {
            Some(session) if result.status == "authenticated" && result.interval == 0 => {
                if let Err(error) = validate_reply(&session, (self.now)()) {
                    self.abort_login(generation, pending, Some(session), error)
                        .await?;
                    return Err(error);
                }
                session
            }
            other => {
                self.abort_login(generation, pending, other, AuthError::Unavailable)
                    .await?;
                return Err(AuthError::Unavailable);
            }
        };
        let save = session.clone();
        let p = pending.clone();
        let result = self
            .store
            .change(move |s| {
                if !is_pending(s, generation, &p) {
                    s.revoke(&save)?;
                    return Ok(false);
                }
                s.active = Some(save);
                s.pending = None;
                s.last_error = None;
                s.refresh_needed = false;
                Ok(true)
            })
            .await;
        match result {
            Ok(true) => self.summary().await,
            Ok(false) => Err(AuthError::Conflict),
            Err(error) => {
                let _ = self
                    .abort_login(generation, pending, Some(session), AuthError::LoginRequired)
                    .await;
                Err(error)
            }
        }
    }
    async fn abort_login(
        &self,
        generation: u64,
        pending: Pending,
        session: Option<Session>,
        error: AuthError,
    ) -> Result<()> {
        self.store
            .change(move |s| {
                if is_pending(s, generation, &pending) {
                    s.disable()?;
                    s.last_error = Some(error);
                }
                s.cancel(&pending)?;
                if let Some(session) = session.filter(|v| v.validate().is_ok()) {
                    s.revoke(&session)?;
                }
                Ok(())
            })
            .await
    }
    pub async fn access_token(&self) -> Result<AccessGrant> {
        let _operation = self.store.operation_lock("refresh.lock").await?;
        let snapshot = self.store.read().await?;
        let Some(active) = snapshot.active else {
            return Err(match snapshot.last_error {
                Some(AuthError::MembershipRequired) => AuthError::MembershipRequired,
                Some(AuthError::SessionExpired) => AuthError::SessionExpired,
                _ => AuthError::LoginRequired,
            });
        };
        let now = (self.now)();
        if now <= 0 {
            return Err(AuthError::Unavailable);
        }
        if snapshot.refreshing || now >= active.refresh_expires_at {
            self.abort_refresh(snapshot.generation, active, None, AuthError::SessionExpired)
                .await?;
            return Err(AuthError::SessionExpired);
        }
        // A grant capped by the absolute family deadline cannot be extended.
        if !snapshot.refresh_needed
            && (active.access_expires_at > now.saturating_add(REFRESH_LEAD_SECONDS)
                || active.access_expires_at == active.refresh_expires_at)
        {
            return Ok(Self::grant(snapshot.generation, &active));
        }
        let generation = snapshot.generation;
        let old = active.clone();
        self.store
            .change(move |s| {
                s.reserve_operation(now)?;
                if !is_active(s, generation, &old) {
                    return Err(AuthError::Conflict);
                }
                s.refreshing = true;
                Ok(())
            })
            .await?;
        let result = self
            .wire
            .refresh(encode(&Refresh {
                refresh_token: &active.refresh_token,
            })?)
            .await;
        let result = match result {
            RefreshResult::Complete(result) => result.and_then(|r| parse::<Session>(r, 200)),
            RefreshResult::ConnectFailed => {
                // Only a connect failure proves that this refresh token was not sent.
                let old = active.clone();
                self.store
                    .change(move |s| {
                        if is_active(s, generation, &old) && s.refreshing {
                            s.refreshing = false;
                            s.refresh_needed = true;
                            s.last_error = Some(AuthError::Unavailable);
                        }
                        Ok(())
                    })
                    .await?;
                return Err(AuthError::Unavailable);
            }
        };
        let session = match result {
            Ok(s) => s,
            Err(error) => {
                let reason = if error == AuthError::MembershipRequired {
                    error
                } else {
                    AuthError::SessionExpired
                };
                self.abort_refresh(generation, active, None, reason).await?;
                return Err(error);
            }
        };
        if session.session_id != active.session_id
            || session.policy_epoch != active.policy_epoch
            || session.user_id != active.user_id
            || session.organization_id != active.organization_id
            || session.refresh_expires_at != active.refresh_expires_at
            || session.refresh_token == active.refresh_token
            || session.access_token == active.access_token
        {
            self.abort_refresh(generation, active, Some(session), AuthError::SessionExpired)
                .await?;
            return Err(AuthError::SessionExpired);
        }
        if let Err(error) = validate_reply(&session, (self.now)()) {
            self.abort_refresh(generation, active, Some(session), error)
                .await?;
            return Err(error);
        }
        let old = active.clone();
        let save = session.clone();
        let committed = self
            .store
            .change(move |s| {
                if !is_active(s, generation, &old) || !s.refreshing {
                    s.revoke(&save)?;
                    return Ok(false);
                }
                s.active = Some(save);
                s.refreshing = false;
                s.refresh_needed = false;
                s.last_error = None;
                Ok(true)
            })
            .await;
        match committed {
            Ok(true) => Ok(Self::grant(generation, &session)),
            Ok(false) => Err(AuthError::Conflict),
            Err(error) => {
                let _ = self
                    .abort_refresh(generation, active, Some(session), AuthError::SessionExpired)
                    .await;
                Err(error)
            }
        }
    }

    // Health probes are read-only: their shorter timeout must never abandon a
    // refresh rotation that belongs to a model request or another process.
    pub async fn current_grant(&self) -> Result<AccessGrant> {
        let snapshot = self.store.read().await?;
        let active = snapshot.active.ok_or(AuthError::LoginRequired)?;
        if snapshot.refreshing {
            return Err(AuthError::Unavailable);
        }
        if active.access_expires_at <= (self.now)() || active.refresh_expires_at <= (self.now)() {
            return Err(AuthError::SessionExpired);
        }
        Ok(Self::grant(snapshot.generation, &active))
    }
    fn grant(generation: u64, session: &Session) -> AccessGrant {
        AccessGrant {
            token: session.access_token.clone(),
            generation,
            session_id: session.session_id.clone(),
            expires_at: session.access_expires_at,
        }
    }
    async fn abort_refresh(
        &self,
        generation: u64,
        old: Session,
        returned: Option<Session>,
        reason: AuthError,
    ) -> Result<()> {
        self.store
            .change(move |s| {
                if is_active(s, generation, &old) {
                    s.disable()?;
                    s.last_error = Some(reason);
                }
                s.revoke(&old)?;
                if let Some(session) = returned.filter(|v| v.validate().is_ok()) {
                    s.revoke(&session)?;
                }
                Ok(())
            })
            .await
    }
    pub async fn feedback(&self, grant: &AccessGrant, error: AuthError) -> Result<()> {
        let generation = grant.generation;
        let family = grant.session_id.clone();
        let token = grant.token.clone();
        self.store
            .change(move |s| {
                if s.generation != generation
                    || !s.active.as_ref().is_some_and(|v| v.session_id == family)
                {
                    return Ok(());
                }
                match error {
                    AuthError::SessionExpired => {
                        if !s.active.as_ref().is_some_and(|v| v.access_token == token) {
                            return Ok(());
                        }
                        s.refresh_needed = true;
                    }
                    AuthError::MembershipRequired | AuthError::LoginRequired => {
                        s.disable()?;
                    }
                    AuthError::Unavailable => {}
                    _ => return Err(AuthError::InvalidState),
                }
                s.last_error = Some(error);
                Ok(())
            })
            .await
    }

    pub async fn confirmed(&self, grant: &AccessGrant) -> Result<()> {
        if self.store.read().await?.last_error.is_none() {
            return Ok(());
        }
        let generation = grant.generation;
        let family = grant.session_id.clone();
        self.store
            .change(move |s| {
                if s.generation == generation
                    && s.active.as_ref().is_some_and(|v| v.session_id == family)
                {
                    s.last_error = None;
                }
                Ok(())
            })
            .await
    }
    pub async fn logout(&self) -> Result<AuthSummary> {
        self.store
            .change(|s| {
                s.disable()?;
                s.last_error = None;
                Ok(())
            })
            .await?;
        let _ = self.recover_cleanup().await;
        self.summary().await
    }
    pub async fn recover_cleanup(&self) -> Result<()> {
        tokio::time::timeout(Duration::from_secs(20), self.cleanup())
            .await
            .map_err(|_| AuthError::Unavailable)?
    }

    pub async fn recover(&self) -> Result<AuthSummary> {
        // A held operation lock distinguishes abandoned markers from another
        // live process. Never hold the login and refresh locks together.
        {
            let _operation = self.store.operation_lock("refresh.lock").await?;
            let snapshot = self.store.read().await?;
            if snapshot.refreshing {
                if let Some(active) = snapshot.active {
                    self.abort_refresh(
                        snapshot.generation,
                        active,
                        None,
                        AuthError::SessionExpired,
                    )
                    .await?;
                }
            }
        }
        {
            let _operation = self.store.operation_lock("login.lock").await?;
            let snapshot = self.store.read().await?;
            if let Some(pending) = snapshot.pending {
                if pending.redeeming || pending.created_at.saturating_add(600) <= (self.now)() {
                    let error = if pending.redeeming {
                        AuthError::LoginRequired
                    } else {
                        AuthError::LoginExpired
                    };
                    self.abort_login(snapshot.generation, pending, None, error)
                        .await?;
                }
            }
        }
        let _ = self.recover_cleanup().await;
        self.summary().await
    }

    /// Native hosts drive this independently of WebView polling or model traffic.
    pub async fn maintain(&self) -> Result<AuthSummary> {
        let summary = self.recover().await?;
        if summary.verification_uri.is_some() {
            self.poll().await?;
        } else if summary.account.is_some() {
            self.access_token().await?;
        }
        self.summary().await
    }

    pub async fn run_maintenance(&self, stop: tokio::sync::watch::Receiver<bool>) {
        self.run_maintenance_with_errors(stop, |_| {}).await;
    }

    pub async fn run_maintenance_with_errors(
        &self,
        mut stop: tokio::sync::watch::Receiver<bool>,
        report: impl Fn(AuthError),
    ) {
        let mut failures = 0u32;
        loop {
            if *stop.borrow() {
                break;
            }
            let result = tokio::select! {
                _ = stop.changed() => break,
                result = self.maintain() => result,
            };
            let seconds = match result {
                Ok(summary) => {
                    failures = 0;
                    if summary.verification_uri.is_some() {
                        5
                    } else {
                        15
                    }
                }
                Err(error) => {
                    report(error);
                    failures = (failures + 1).min(4);
                    (5u64 << failures).min(60)
                }
            };
            tokio::select! {
                _ = stop.changed() => break,
                _ = tokio::time::sleep(Duration::from_secs(seconds)) => {}
            }
        }
    }

    async fn cleanup(&self) -> Result<()> {
        let _operation = self.store.operation_lock("cleanup.lock").await?;
        let now = (self.now)();
        let snapshot = self
            .store
            .change(move |s| {
                s.prune(now);
                Ok(s.clone())
            })
            .await?;
        let mut failed = false;
        for todo in snapshot.cancellations {
            let result = self
                .wire
                .post(
                    Route::Cancel,
                    encode(&Proof {
                        transaction: &todo.transaction,
                        verifier: &todo.verifier,
                    })?,
                )
                .await;
            let accepted = match result {
                Ok(reply) => {
                    reply.status == 204
                        || matches!(
                            remote_error(&reply),
                            AuthError::LoginExpired
                                | AuthError::LoginCancelled
                                | AuthError::LoginDenied
                        )
                }
                Err(_) => false,
            };
            if accepted {
                self.store
                    .change(move |s| {
                        s.cancellations
                            .retain(|v| v.transaction != todo.transaction);
                        Ok(())
                    })
                    .await?;
            } else {
                failed = true;
            }
        }
        for todo in snapshot.revocations {
            let result = self
                .wire
                .post(
                    Route::Logout,
                    encode(&Refresh {
                        refresh_token: &todo.token,
                    })?,
                )
                .await;
            if result.is_ok_and(|reply| reply.status == 204) {
                self.store
                    .change(move |s| {
                        s.revocations.retain(|v| v.family != todo.family);
                        Ok(())
                    })
                    .await?;
            } else {
                failed = true;
            }
        }
        if failed {
            return Err(AuthError::Unavailable);
        }
        Ok(())
    }
}
