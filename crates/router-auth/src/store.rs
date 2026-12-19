use crate::{
    wire::{valid_token, NativeStarted, Session},
    AuthError, Result, ORIGIN,
};
use router_identity::private_files;
use serde::{Deserialize, Serialize};
use std::{
    fmt,
    path::{Path, PathBuf},
};
use zeroize::Zeroizing;

const MAX_TODOS: usize = 32;
const CLOCK_DIAGNOSTIC: &str = "clock-skew.generation";

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Pending {
    pub verifier: Zeroizing<String>,
    pub kind: String,
    pub label: String,
    pub created_at: i64,
    pub next_poll: i64,
    pub started: Option<NativeStarted>,
    pub redeeming: bool,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Revoke {
    pub family: String,
    pub token: Zeroizing<String>,
    pub expires_at: i64,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Cancel {
    pub transaction: String,
    pub verifier: Zeroizing<String>,
    pub expires_at: i64,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct State {
    schema_version: u32,
    origin: String,
    pub generation: u64,
    pub active: Option<Session>,
    pub pending: Option<Pending>,
    pub refreshing: bool,
    pub refresh_needed: bool,
    pub revocations: Vec<Revoke>,
    pub cancellations: Vec<Cancel>,
    pub last_error: Option<AuthError>,
}
impl Default for State {
    fn default() -> Self {
        Self {
            schema_version: 1,
            origin: ORIGIN.into(),
            generation: 0,
            active: None,
            pending: None,
            refreshing: false,
            refresh_needed: false,
            revocations: Vec::new(),
            cancellations: Vec::new(),
            last_error: None,
        }
    }
}
impl State {
    fn validate(&self) -> Result<()> {
        if self.schema_version != 1
            || self.origin != ORIGIN
            || self.revocations.len() + usize::from(self.active.is_some()) > MAX_TODOS
            || self.cancellations.len() > MAX_TODOS
            || self.refreshing && self.active.is_none()
            || self.active.is_some() && self.pending.is_some()
        {
            return Err(AuthError::InvalidState);
        }
        if let Some(active) = &self.active {
            active.validate()?;
        }
        if let Some(pending) = &self.pending {
            if !valid_token(&pending.verifier)
                || !matches!(pending.kind.as_str(), "cli" | "desktop")
                || pending.label.is_empty()
                || pending.label.len() > 128
                || pending.label.chars().any(char::is_control)
                || pending.created_at <= 0
                || pending.next_poll < 0
                || pending.redeeming && pending.started.is_none()
            {
                return Err(AuthError::InvalidState);
            }
            if let Some(started) = &pending.started {
                started.validate().map_err(|_| AuthError::InvalidState)?;
            }
        }
        for v in &self.revocations {
            if !valid_token(&v.family) || !valid_token(&v.token) || v.expires_at <= 0 {
                return Err(AuthError::InvalidState);
            }
        }
        for v in &self.cancellations {
            if !valid_token(&v.transaction) || !valid_token(&v.verifier) || v.expires_at <= 0 {
                return Err(AuthError::InvalidState);
            }
        }
        Ok(())
    }
    pub fn next_generation(&mut self) -> Result<()> {
        self.generation = self
            .generation
            .checked_add(1)
            .ok_or(AuthError::InvalidState)?;
        Ok(())
    }
    pub fn prune(&mut self, now: i64) {
        self.revocations.retain(|v| v.expires_at > now);
        self.cancellations.retain(|v| v.expires_at > now);
    }
    pub fn reserve_operation(&mut self, now: i64) -> Result<()> {
        self.prune(now);
        // Leave room for one late refresh and one late login response after logout.
        if self.revocations.len() + usize::from(self.active.is_some()) >= MAX_TODOS - 4
            || self.cancellations.len() >= MAX_TODOS - 4
        {
            return Err(AuthError::Busy);
        }
        Ok(())
    }
    pub fn revoke(&mut self, session: &Session) -> Result<()> {
        if !self
            .revocations
            .iter()
            .any(|v| v.family == session.session_id)
        {
            if self.revocations.len() >= MAX_TODOS {
                return Err(AuthError::Busy);
            }
            self.revocations.push(Revoke {
                family: session.session_id.clone(),
                token: session.refresh_token.clone(),
                expires_at: session.refresh_expires_at,
            });
        }
        Ok(())
    }
    pub fn cancel(&mut self, pending: &Pending) -> Result<()> {
        if let Some(started) = &pending.started {
            if !self
                .cancellations
                .iter()
                .any(|v| v.transaction == started.transaction)
            {
                if self.cancellations.len() >= MAX_TODOS {
                    return Err(AuthError::Busy);
                }
                self.cancellations.push(Cancel {
                    transaction: started.transaction.clone(),
                    verifier: pending.verifier.clone(),
                    expires_at: pending.created_at.saturating_add(600),
                });
            }
        }
        Ok(())
    }
    pub fn disable(&mut self) -> Result<()> {
        if let Some(active) = self.active.take() {
            self.revoke(&active)?;
        }
        if let Some(pending) = self.pending.take() {
            self.cancel(&pending)?;
        }
        self.refreshing = false;
        self.refresh_needed = false;
        self.next_generation()
    }
}

#[derive(Clone)]
pub struct AuthStore {
    root: PathBuf,
    #[cfg(test)]
    pub(crate) fail_write: std::sync::Arc<std::sync::atomic::AtomicBool>,
}
impl fmt::Debug for AuthStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AuthStore").finish_non_exhaustive()
    }
}
impl AuthStore {
    /// Keep local management available; every credential read still validates state.
    pub fn for_runtime(data_dir: &Path) -> Result<Self> {
        let root = data_dir.join("auth");
        private_files::directory(&root)?;
        Ok(Self {
            root,
            #[cfg(test)]
            fail_write: Default::default(),
        })
    }
    pub fn open(data_dir: &Path) -> Result<Self> {
        let store = Self::for_runtime(data_dir)?;
        let _ = store.read_sync()?;
        Ok(store)
    }
    fn load(&self) -> Result<State> {
        let state = match private_files::read(&self.root.join("state.json"))? {
            Some(data) => {
                serde_json::from_slice::<State>(&data).map_err(|_| AuthError::InvalidState)?
            }
            None => State::default(),
        };
        state.validate()?;
        Ok(state)
    }
    fn persist(&self, mut state: State) -> Result<()> {
        state.validate()?;
        // v0.6.4 rejects both unknown fields and unknown error variants in schema 1.
        let clock_skew = state.last_error == Some(AuthError::ClockSkew);
        if clock_skew {
            state.last_error = Some(AuthError::SessionExpired);
        }
        let data = Zeroizing::new(serde_json::to_vec(&state).map_err(|_| AuthError::Storage)?);
        if data.len() > 512 * 1024 {
            return Err(AuthError::Busy);
        }
        #[cfg(test)]
        if self
            .fail_write
            .swap(false, std::sync::atomic::Ordering::SeqCst)
        {
            return Err(AuthError::Storage);
        }
        private_files::atomic_write(&self.root.join("state.json"), &data)?;
        // Diagnostics must never prevent a durable disable or revocation.
        if clock_skew {
            let _ = private_files::atomic_write(
                &self.root.join(CLOCK_DIAGNOSTIC),
                state.generation.to_string().as_bytes(),
            );
        }
        Ok(())
    }
    fn read_sync(&self) -> Result<State> {
        let _lock = private_files::Lock::acquire(&self.root.join("state.lock"))?;
        let mut state = self.load()?;
        // Only annotate a terminal snapshot. Transactions always use the canonical state.
        if state.active.is_none()
            && state.pending.is_none()
            && state.last_error == Some(AuthError::SessionExpired)
        {
            if let Ok(Some(marker)) = private_files::read(&self.root.join(CLOCK_DIAGNOSTIC)) {
                if marker.as_slice() == state.generation.to_string().as_bytes() {
                    state.last_error = Some(AuthError::ClockSkew);
                }
            }
        }
        Ok(state)
    }
    pub(crate) async fn read(&self) -> Result<State> {
        let store = self.clone();
        tokio::task::spawn_blocking(move || store.read_sync())
            .await
            .map_err(|_| AuthError::Storage)?
    }
    pub(crate) async fn change<T: Send + 'static>(
        &self,
        f: impl FnOnce(&mut State) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let store = self.clone();
        tokio::task::spawn_blocking(move || {
            let _lock = private_files::Lock::acquire(&store.root.join("state.lock"))?;
            let mut state = store.load()?;
            let value = f(&mut state)?;
            store.persist(state)?;
            Ok(value)
        })
        .await
        .map_err(|_| AuthError::Storage)?
    }
    pub(crate) async fn operation_lock(&self, name: &'static str) -> Result<private_files::Lock> {
        let path = self.root.join(name);
        tokio::task::spawn_blocking(move || {
            private_files::Lock::acquire(&path).map_err(AuthError::from)
        })
        .await
        .map_err(|_| AuthError::Storage)?
    }
}
