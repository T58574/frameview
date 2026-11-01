use std::path::PathBuf;

pub const SETTINGS_FILE_NAME: &str = "siv_settings.yaml";
pub const THUMBNAIL_DB_NAME: &str = "thumbnails.redb";
pub const CRASH_REPORTS_DIR_NAME: &str = "crash_reports";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortablePaths {
    pub base_dir: PathBuf,
    pub settings_file: PathBuf,
    pub thumbnail_db_file: PathBuf,
    pub crash_reports_dir: PathBuf,
}

impl PortablePaths {
    pub fn from_base_dir(base_dir: PathBuf) -> Self {
        let settings_file = base_dir.join(SETTINGS_FILE_NAME);
        let thumbnail_db_file = base_dir.join(THUMBNAIL_DB_NAME);
        let crash_reports_dir = base_dir.join(CRASH_REPORTS_DIR_NAME);
        Self {
            base_dir,
            settings_file,
            thumbnail_db_file,
            crash_reports_dir,
        }
    }

    pub fn discover_executable_dir() -> PathBuf {
        if let Ok(exe_path) = std::env::current_exe()
            && let Some(parent) = exe_path.parent()
        {
            return parent.to_path_buf();
        }
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    }

    pub fn discover_portable() -> Self {
        Self::from_base_dir(Self::discover_executable_dir())
    }
}
