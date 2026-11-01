use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use thiserror::Error;

const DEFAULT_FONT_SIZE: f32 = 14.0;
const MIN_FONT_SIZE: f32 = 12.0;
const MAX_FONT_SIZE: f32 = 32.0;
const DEFAULT_VOLUME: f32 = 1.0;
const DEFAULT_CAR_AUDIO_THRESHOLD: f64 = 3.0;
const DEFAULT_WINDOW_WIDTH: u32 = 1280;
const DEFAULT_WINDOW_HEIGHT: u32 = 800;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("I/O error while accessing configuration: {0}")]
    Io(#[from] std::io::Error),
    #[error("YAML serialization/deserialization error: {0}")]
    Yaml(#[from] serde_yaml::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Dark,
    Light,
    System,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub theme: Theme,
    pub volume: f32,
    pub preload_adjacent: bool,
    pub font_size: f32,
    pub car_audio_threshold_seconds: f64,
    pub recursive_scan: bool,
    pub minimize_to_tray_on_close: bool,
    pub last_directory: Option<String>,
    #[serde(default)]
    pub recent_directories: Vec<String>,
    pub last_audio_file: Option<String>,
    pub window_width: u32,
    pub window_height: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            volume: DEFAULT_VOLUME,
            preload_adjacent: true,
            font_size: DEFAULT_FONT_SIZE,
            car_audio_threshold_seconds: DEFAULT_CAR_AUDIO_THRESHOLD,
            recursive_scan: false,
            minimize_to_tray_on_close: false,
            last_directory: None,
            recent_directories: Vec::new(),
            last_audio_file: None,
            window_width: DEFAULT_WINDOW_WIDTH,
            window_height: DEFAULT_WINDOW_HEIGHT,
        }
    }
}

impl Settings {
    pub fn sanitized(&self) -> Self {
        let mut copy = self.clone();
        copy.volume = copy.volume.clamp(0.0, 1.0);
        copy.font_size = copy.font_size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE);
        if copy.window_width == 0 {
            copy.window_width = DEFAULT_WINDOW_WIDTH;
        }
        if copy.window_height == 0 {
            copy.window_height = DEFAULT_WINDOW_HEIGHT;
        }
        copy
    }

    pub fn load_from<P: AsRef<Path>>(path: P) -> Result<Self, ConfigError> {
        let contents = fs::read_to_string(path)?;
        let settings: Settings = serde_yaml::from_str(&contents)?;
        Ok(settings.sanitized())
    }

    pub fn save_to<P: AsRef<Path>>(&self, path: P) -> Result<(), ConfigError> {
        let path_ref = path.as_ref();
        if let Some(parent) = path_ref.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        let serialized = serde_yaml::to_string(&self.sanitized())?;
        fs::write(path_ref, serialized)?;
        Ok(())
    }

    pub fn load_or_default<P: AsRef<Path>>(path: P) -> Self {
        let path_ref = path.as_ref();
        if !path_ref.exists() {
            return Self::default();
        }
        match Self::load_from(path_ref) {
            Ok(settings) => settings,
            Err(err) => {
                tracing::warn!(
                    path = %path_ref.display(),
                    error = %err,
                    "Failed to parse settings file. Falling back to defaults."
                );
                Self::default()
            }
        }
    }
}
