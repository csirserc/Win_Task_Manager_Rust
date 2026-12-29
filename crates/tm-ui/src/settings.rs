//! User preferences persisted to `%APPDATA%\RustTaskManager\settings.json`.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    Dark,
    Light,
    #[default]
    System,
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
            Self::System => "System",
        }
    }

    pub fn to_egui(self) -> egui::ThemePreference {
        match self {
            Self::Dark => egui::ThemePreference::Dark,
            Self::Light => egui::ThemePreference::Light,
            Self::System => egui::ThemePreference::System,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Accent {
    #[default]
    Sky,
    Violet,
    Emerald,
    Amber,
    Rose,
}

impl Accent {
    pub const ALL: [Accent; 5] = [
        Accent::Sky,
        Accent::Violet,
        Accent::Emerald,
        Accent::Amber,
        Accent::Rose,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Sky => "Sky",
            Self::Violet => "Violet",
            Self::Emerald => "Emerald",
            Self::Amber => "Amber",
            Self::Rose => "Rose",
        }
    }

    pub fn rgb(self) -> (u8, u8, u8) {
        match self {
            Self::Sky => (76, 194, 255),
            Self::Violet => (167, 139, 250),
            Self::Emerald => (52, 211, 153),
            Self::Amber => (251, 191, 36),
            Self::Rose => (251, 113, 133),
        }
    }
}

fn default_interval() -> u64 {
    1000
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemeMode,
    pub accent: Accent,
    /// Sampling interval in milliseconds. One of 1000, 2000 or 5000.
    pub interval_ms: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::default(),
            accent: Accent::default(),
            interval_ms: default_interval(),
        }
    }
}

impl Settings {
    pub const INTERVALS: [u64; 3] = [1000, 2000, 5000];

    pub fn sanitize(&mut self) {
        if !Self::INTERVALS.contains(&self.interval_ms) {
            self.interval_ms = default_interval();
        }
    }

    pub fn config_path() -> Option<PathBuf> {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))?;
        Some(base.join("RustTaskManager").join("settings.json"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default();
        };
        let Ok(text) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        let mut settings: Self = serde_json::from_str(&text).unwrap_or_default();
        settings.sanitize();
        settings
    }

    pub fn save(&self) {
        let Some(path) = Self::config_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }
}
