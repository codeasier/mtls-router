//! Code-owned authentication generations, selected by the native host.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UpstreamAuth {
    PersonalMtls,
    GitcodeOauth,
}

impl UpstreamAuth {
    pub fn kind(self) -> &'static str {
        match self {
            Self::PersonalMtls => "per_user_mtls",
            Self::GitcodeOauth => "gitcode_oauth",
        }
    }

    pub fn protocol_version(self) -> &'static str {
        "1"
    }

    pub fn matches(self, kind: &str, version: &str) -> bool {
        kind == self.kind() && version == self.protocol_version()
    }

    pub fn from_markers(kind: &str, version: &str) -> Option<Self> {
        [Self::PersonalMtls, Self::GitcodeOauth]
            .into_iter()
            .find(|mode| mode.matches(kind, version))
    }
}
