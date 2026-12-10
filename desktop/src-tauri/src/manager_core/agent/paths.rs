use std::path::{Path, PathBuf};

use super::dsh::{
    valid_profile_name, CREDENTIALS_FILE, HOME_PATCH_FILE, MAX_PROFILES, PROFILES_DIR,
    PROFILE_MANIFEST_FILE, PROFILE_PATCH_FILE,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Paths {
    pub config_path: PathBuf,
    pub auth_path: Option<PathBuf>,
}

pub fn claude_paths(home: &Path, config_dir: &str) -> Paths {
    let dir = if config_dir.is_empty() {
        home.join(".claude")
    } else {
        PathBuf::from(config_dir)
    };
    Paths {
        config_path: dir.join("settings.json"),
        auth_path: None,
    }
}

pub fn opencode_paths(home: &Path, config_override: &str) -> Paths {
    if !config_override.is_empty() {
        return Paths {
            config_path: PathBuf::from(config_override),
            auth_path: None,
        };
    }
    let dir = home.join(".config").join("opencode");
    let json_path = dir.join("opencode.json");
    let jsonc_path = dir.join("opencode.jsonc");
    if is_regular_file(&json_path) {
        return Paths {
            config_path: json_path,
            auth_path: None,
        };
    }
    if is_regular_file(&jsonc_path) {
        return Paths {
            config_path: jsonc_path,
            auth_path: None,
        };
    }
    Paths {
        config_path: json_path,
        auth_path: None,
    }
}

pub fn codex_paths(home: &Path, codex_home: &str) -> Paths {
    let dir = if codex_home.is_empty() {
        home.join(".codex")
    } else {
        PathBuf::from(codex_home)
    };
    Paths {
        config_path: dir.join("config.toml"),
        auth_path: Some(dir.join("auth.json")),
    }
}

pub fn is_regular_file(path: &Path) -> bool {
    std::fs::metadata(path)
        .map(|info| info.is_file())
        .unwrap_or(false)
}

/// One discovered dsh profile and the patch document this manager may edit.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DshProfilePaths {
    pub name: String,
    pub patch_path: PathBuf,
    pub manifest_path: PathBuf,
}

/// Harness-level dsh locations. Profiles are discovered, never invented: this
/// manager only edits patches that already belong to an installed profile.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DshPaths {
    pub home: PathBuf,
    pub home_patch_path: PathBuf,
    pub credentials_path: PathBuf,
    pub profiles: Vec<DshProfilePaths>,
}

pub fn dsh_home(home: &Path, dsh_home: &str) -> PathBuf {
    if dsh_home.is_empty() {
        home.join(".dsh")
    } else {
        PathBuf::from(dsh_home)
    }
}

/// Profiles under `<home>/profiles`, sorted by name.
///
/// A directory only counts as a profile when its name is usable and it carries
/// the `package.json` manifest dsh locks while editing that profile.
pub fn discover_dsh_profiles(home: &Path) -> Vec<DshProfilePaths> {
    let root = home.join(PROFILES_DIR);
    let Ok(entries) = std::fs::read_dir(&root) else {
        return Vec::new();
    };
    let mut profiles: Vec<DshProfilePaths> = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !valid_profile_name(&name) {
            continue;
        }
        let Ok(info) = entry.metadata() else {
            continue;
        };
        if !info.is_dir() {
            continue;
        }
        let dir = entry.path();
        let manifest_path = dir.join(PROFILE_MANIFEST_FILE);
        if !is_regular_file(&manifest_path) {
            continue;
        }
        profiles.push(DshProfilePaths {
            name,
            patch_path: dir.join(PROFILE_PATCH_FILE),
            manifest_path,
        });
    }
    profiles.sort_by(|left, right| left.name.cmp(&right.name));
    profiles.truncate(MAX_PROFILES);
    profiles
}

pub fn dsh_paths(home: &Path, dsh_home_override: &str) -> DshPaths {
    let home = dsh_home(home, dsh_home_override);
    DshPaths {
        home_patch_path: home.join(HOME_PATCH_FILE),
        credentials_path: home.join(CREDENTIALS_FILE),
        profiles: discover_dsh_profiles(&home),
        home,
    }
}
