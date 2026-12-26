use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

const KEYRING_SERVICE: &str = "VoiceLink";
const KEYRING_USER: &str = "direct-call-passphrase";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Binding {
    pub code: u32,
    pub label: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub display_name: String,
    pub port: u16,
    pub input_device: Option<String>,
    pub output_device: Option<String>,
    pub remember_password: bool,
    pub push_to_talk: bool,
    pub talk: Option<Binding>,
    pub toggle_mute: Option<Binding>,
    pub delay_ms: u32,
    pub threshold: f32,
    pub automatic: bool,
    pub mic: f32,
    pub peer: f32,
    pub hpf: bool,
    pub gate: bool,
    pub compressor: bool,
    pub chimes: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            display_name: "Guest".into(),
            port: 48001,
            input_device: None,
            output_device: None,
            remember_password: false,
            push_to_talk: false,
            talk: Some(crate::hotkeys::default_talk()),
            toggle_mute: None,
            delay_ms: 100,
            threshold: -52.0,
            automatic: true,
            mic: 1.0,
            peer: 1.0,
            hpf: true,
            gate: true,
            compressor: true,
            chimes: true,
        }
    }
}
impl Settings {
    pub fn config_path() -> Option<PathBuf> {
        ProjectDirs::from("io", "voicelink", "VoiceLink")
            .map(|dirs| dirs.config_dir().join("calls.toml"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default();
        };
        match fs::read_to_string(&path) {
            Ok(raw) => toml::from_str::<Self>(&raw).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let Some(path) = Self::config_path() else {
            return Err("Could not determine OS config directory.".to_string());
        };
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create config directory: {e}"))?;
        }
        let encoded = toml::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize configuration: {e}"))?;
        fs::write(&path, encoded).map_err(|e| format!("Failed to write config file: {e}"))
    }
}

/// Load saved passphrase from the OS Credential Manager / Keychain.
pub fn load_saved_password() -> Result<Option<String>, String> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER)
        .map_err(|e| format!("Keyring initialization failed: {e}"))?;
    match entry.get_password() {
        Ok(pw) => Ok(Some(pw)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(format!("Could not read saved password: {e}")),
    }
}

/// Store passphrase securely in the OS Credential Manager / Keychain.
pub fn save_password(password: &str) -> Result<(), String> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER)
        .map_err(|e| format!("Keyring initialization failed: {e}"))?;
    entry
        .set_password(password)
        .map_err(|e| format!("Failed to store password in OS keyring: {e}"))
}

/// Remove stored passphrase from the OS Credential Manager / Keychain.
pub fn delete_saved_password() -> Result<(), String> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER)
        .map_err(|e| format!("Keyring initialization failed: {e}"))?;
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(format!("Failed to delete password from OS keyring: {e}")),
    }
}
