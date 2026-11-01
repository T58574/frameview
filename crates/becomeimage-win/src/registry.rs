//! Windows file associations manager operating strictly under `HKCU\Software\Classes`.
//!
//! Provides non-elevated per-user registry registration and unregistration
//! for "Open With" menus and supported file types.

use std::path::{Path, PathBuf};
use thiserror::Error;

pub const HKCU_CLASSES_ROOT: &str = r"HKCU\Software\Classes";
pub const HKCU_APPLICATIONS_ROOT: &str = r"HKCU\Software\Classes\Applications";
pub const APP_EXE_NAME: &str = "becomeimage.exe";
pub const DEFAULT_APP_NAME: &str = "BecomeImage";
pub const DEFAULT_COMPANY_NAME: &str = "BecomeImage Contributors";
pub const PROGID_NAME: &str = "BecomeImage.Media";
pub const PROGID_DESCRIPTION: &str = "BecomeImage Media File";

/// Canonical list of supported media extensions for shell registration.
pub const DEFAULT_SUPPORTED_EXTENSIONS: &[&str] = &[
    ".jpg", ".jpeg", ".png", ".webp", ".jxl", ".avif", ".avifs", ".gif", ".bmp", ".tiff",
    ".tif", ".ico", ".qoi", ".exr", ".hdr", ".heic", ".heif", ".hif", ".mp4", ".mkv", ".avi",
    ".mov", ".wmv", ".flv", ".webm", ".ts", ".m4v", ".3gp", ".mp3", ".flac", ".ogg", ".wav",
    ".aac", ".m4a", ".ape",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistryValueType {
    Sz,
    ExpandSz,
    Dword,
}

impl RegistryValueType {
    pub fn as_reg_type_str(&self) -> &'static str {
        match self {
            Self::Sz => "REG_SZ",
            Self::ExpandSz => "REG_EXPAND_SZ",
            Self::Dword => "REG_DWORD",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryEntry {
    pub key: String,
    pub value_name: Option<String>,
    pub value_data: String,
    pub value_type: RegistryValueType,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryCommand {
    pub program: String,
    pub args: Vec<String>,
}

impl RegistryCommand {
    pub fn to_command_line(&self) -> String {
        let quoted_args: Vec<String> = self
            .args
            .iter()
            .map(|arg| {
                if arg.contains(' ') || arg.contains('\\') {
                    format!("\"{}\"", arg)
                } else {
                    arg.clone()
                }
            })
            .collect();
        format!("{} {}", self.program, quoted_args.join(" "))
    }
}

#[derive(Debug, Error)]
pub enum RegistryError {
    #[error("Execution failed for command '{0}': {1}")]
    ExecutionFailed(String, String),
    #[error("Invalid executable path: {0}")]
    InvalidPath(String),
    #[error("Security violation: registry target must be strictly under HKCU (got: {0})")]
    SecurityViolation(String),
    #[error("IO error during registry operation: {0}")]
    Io(#[from] std::io::Error),
}

/// Validates that a registry key starts strictly with HKCU or HKEY_CURRENT_USER
/// and does not touch HKLM / HKEY_LOCAL_MACHINE.
pub fn validate_hkcu_only(key: &str) -> Result<(), RegistryError> {
    let upper = key.to_ascii_uppercase();
    if upper.contains("HKLM") || upper.contains("HKEY_LOCAL_MACHINE") {
        return Err(RegistryError::SecurityViolation(format!(
            "Forbidden machine hive target (requires elevation): {key}"
        )));
    }
    if !upper.starts_with("HKCU") && !upper.starts_with("HKEY_CURRENT_USER") {
        return Err(RegistryError::SecurityViolation(format!(
            "Target path is not in HKCU: {key}"
        )));
    }
    Ok(())
}

/// Manager for generating, inspecting, applying, and unregistering Windows file associations.
#[derive(Debug, Clone)]
pub struct FileAssociationManager {
    pub exe_path: PathBuf,
    pub app_name: String,
    pub company_name: String,
    pub supported_extensions: Vec<String>,
}

impl FileAssociationManager {
    pub fn new<P: AsRef<Path>>(exe_path: P) -> Self {
        Self {
            exe_path: exe_path.as_ref().to_path_buf(),
            app_name: DEFAULT_APP_NAME.to_string(),
            company_name: DEFAULT_COMPANY_NAME.to_string(),
            supported_extensions: DEFAULT_SUPPORTED_EXTENSIONS
                .iter()
                .map(|s| s.to_string())
                .collect(),
        }
    }

    pub fn with_extensions(mut self, extensions: Vec<String>) -> Self {
        self.supported_extensions = extensions
            .into_iter()
            .map(|ext| {
                if ext.starts_with('.') {
                    ext
                } else {
                    format!(".{ext}")
                }
            })
            .collect();
        self
    }

    pub fn with_metadata(mut self, app_name: String, company_name: String) -> Self {
        self.app_name = app_name;
        self.company_name = company_name;
        self
    }

    /// Generates structured registry entries to be registered under HKCU.
    pub fn generate_registration_entries(&self) -> Result<Vec<RegistryEntry>, RegistryError> {
        let mut entries = Vec::new();
        let exe_path_str = self
            .exe_path
            .to_str()
            .ok_or_else(|| RegistryError::InvalidPath("Non-UTF8 executable path".into()))?;

        let app_key = format!(r"{HKCU_APPLICATIONS_ROOT}\{APP_EXE_NAME}");
        validate_hkcu_only(&app_key)?;

        // 1. Applications\becomeimage.exe metadata
        entries.push(RegistryEntry {
            key: app_key.clone(),
            value_name: None,
            value_data: self.app_name.clone(),
            value_type: RegistryValueType::Sz,
        });
        entries.push(RegistryEntry {
            key: app_key.clone(),
            value_name: Some("FriendlyAppName".into()),
            value_data: self.app_name.clone(),
            value_type: RegistryValueType::Sz,
        });
        entries.push(RegistryEntry {
            key: app_key.clone(),
            value_name: Some("ApplicationCompany".into()),
            value_data: self.company_name.clone(),
            value_type: RegistryValueType::Sz,
        });

        // DefaultIcon and open command
        let app_icon_key = format!(r"{app_key}\DefaultIcon");
        validate_hkcu_only(&app_icon_key)?;
        entries.push(RegistryEntry {
            key: app_icon_key,
            value_name: None,
            value_data: format!("\"{exe_path_str}\",0"),
            value_type: RegistryValueType::Sz,
        });

        let app_cmd_key = format!(r"{app_key}\shell\open\command");
        validate_hkcu_only(&app_cmd_key)?;
        entries.push(RegistryEntry {
            key: app_cmd_key,
            value_name: None,
            value_data: format!("\"{exe_path_str}\" \"%1\""),
            value_type: RegistryValueType::Sz,
        });

        // SupportedTypes subkey
        let supported_key = format!(r"{app_key}\SupportedTypes");
        validate_hkcu_only(&supported_key)?;
        for ext in &self.supported_extensions {
            entries.push(RegistryEntry {
                key: supported_key.clone(),
                value_name: Some(ext.clone()),
                value_data: String::new(),
                value_type: RegistryValueType::Sz,
            });
        }

        // 2. ProgID: HKCU\Software\Classes\BecomeImage.Media
        let progid_key = format!(r"{HKCU_CLASSES_ROOT}\{PROGID_NAME}");
        validate_hkcu_only(&progid_key)?;
        entries.push(RegistryEntry {
            key: progid_key.clone(),
            value_name: None,
            value_data: PROGID_DESCRIPTION.into(),
            value_type: RegistryValueType::Sz,
        });

        let progid_icon_key = format!(r"{progid_key}\DefaultIcon");
        validate_hkcu_only(&progid_icon_key)?;
        entries.push(RegistryEntry {
            key: progid_icon_key,
            value_name: None,
            value_data: format!("\"{exe_path_str}\",0"),
            value_type: RegistryValueType::Sz,
        });

        let progid_cmd_key = format!(r"{progid_key}\shell\open\command");
        validate_hkcu_only(&progid_cmd_key)?;
        entries.push(RegistryEntry {
            key: progid_cmd_key,
            value_name: None,
            value_data: format!("\"{exe_path_str}\" \"%1\""),
            value_type: RegistryValueType::Sz,
        });

        // 3. Associations for each extension under HKCU\Software\Classes\<ext>
        for ext in &self.supported_extensions {
            let open_with_list_key =
                format!(r"{HKCU_CLASSES_ROOT}\{ext}\OpenWithList\{APP_EXE_NAME}");
            validate_hkcu_only(&open_with_list_key)?;
            entries.push(RegistryEntry {
                key: open_with_list_key,
                value_name: None,
                value_data: String::new(),
                value_type: RegistryValueType::Sz,
            });

            let open_with_progids_key = format!(r"{HKCU_CLASSES_ROOT}\{ext}\OpenWithProgids");
            validate_hkcu_only(&open_with_progids_key)?;
            entries.push(RegistryEntry {
                key: open_with_progids_key,
                value_name: Some(PROGID_NAME.into()),
                value_data: String::new(),
                value_type: RegistryValueType::Sz,
            });
        }

        Ok(entries)
    }

    /// Generates executable `reg add` commands.
    pub fn generate_reg_add_commands(&self) -> Result<Vec<RegistryCommand>, RegistryError> {
        let entries = self.generate_registration_entries()?;
        let mut commands = Vec::with_capacity(entries.len());

        for entry in entries {
            let mut args = vec!["add".into(), entry.key.clone()];
            if let Some(ref val_name) = entry.value_name {
                args.push("/v".into());
                args.push(val_name.clone());
            } else {
                args.push("/ve".into());
            }
            args.push("/t".into());
            args.push(entry.value_type.as_reg_type_str().into());
            args.push("/d".into());
            args.push(entry.value_data);
            args.push("/f".into());

            commands.push(RegistryCommand {
                program: "reg".into(),
                args,
            });
        }

        Ok(commands)
    }

    /// Generates standard Windows Registry script (.reg) content.
    pub fn generate_reg_file(&self) -> Result<String, RegistryError> {
        let entries = self.generate_registration_entries()?;
        let mut script = String::from("Windows Registry Editor Version 5.00\r\n\r\n");

        use std::collections::BTreeMap;
        let mut grouped: BTreeMap<String, Vec<&RegistryEntry>> = BTreeMap::new();
        for entry in &entries {
            // Replace HKCU with HKEY_CURRENT_USER for standard .reg files
            let full_key = if entry.key.starts_with("HKCU\\") {
                entry.key.replacen("HKCU\\", "HKEY_CURRENT_USER\\", 1)
            } else {
                entry.key.clone()
            };
            grouped.entry(full_key).or_default().push(entry);
        }

        for (key, items) in grouped {
            script.push_str(&format!("[{key}]\r\n"));
            for item in items {
                let escaped_data = item.value_data.replace('\\', "\\\\").replace('"', "\\\"");
                if let Some(ref val_name) = item.value_name {
                    script.push_str(&format!("\"{val_name}\"=\"{escaped_data}\"\r\n"));
                } else {
                    script.push_str(&format!("@=\"{escaped_data}\"\r\n"));
                }
            }
            script.push_str("\r\n");
        }

        Ok(script)
    }

    /// Generates the list of registry keys and values to delete during unregistration.
    pub fn generate_unregister_commands(&self) -> Result<Vec<RegistryCommand>, RegistryError> {
        let mut commands = Vec::new();

        // 1. Delete application key
        let app_key = format!(r"{HKCU_APPLICATIONS_ROOT}\{APP_EXE_NAME}");
        validate_hkcu_only(&app_key)?;
        commands.push(RegistryCommand {
            program: "reg".into(),
            args: vec!["delete".into(), app_key, "/f".into()],
        });

        // 2. Delete ProgID key
        let progid_key = format!(r"{HKCU_CLASSES_ROOT}\{PROGID_NAME}");
        validate_hkcu_only(&progid_key)?;
        commands.push(RegistryCommand {
            program: "reg".into(),
            args: vec!["delete".into(), progid_key, "/f".into()],
        });

        // 3. For each extension, delete OpenWithList entry and OpenWithProgids value
        for ext in &self.supported_extensions {
            let open_with_list_key =
                format!(r"{HKCU_CLASSES_ROOT}\{ext}\OpenWithList\{APP_EXE_NAME}");
            validate_hkcu_only(&open_with_list_key)?;
            commands.push(RegistryCommand {
                program: "reg".into(),
                args: vec!["delete".into(), open_with_list_key, "/f".into()],
            });

            let open_with_progids_key = format!(r"{HKCU_CLASSES_ROOT}\{ext}\OpenWithProgids");
            validate_hkcu_only(&open_with_progids_key)?;
            commands.push(RegistryCommand {
                program: "reg".into(),
                args: vec![
                    "delete".into(),
                    open_with_progids_key,
                    "/v".into(),
                    PROGID_NAME.into(),
                    "/f".into(),
                ],
            });
        }

        Ok(commands)
    }

    /// Generates unregistration .reg file content.
    pub fn generate_unregister_reg_file(&self) -> Result<String, RegistryError> {
        let mut script = String::from("Windows Registry Editor Version 5.00\r\n\r\n");

        let app_key = format!(r"HKEY_CURRENT_USER\Software\Classes\Applications\{APP_EXE_NAME}");
        let progid_key = format!(r"HKEY_CURRENT_USER\Software\Classes\{PROGID_NAME}");

        script.push_str(&format!("[-{app_key}]\r\n\r\n"));
        script.push_str(&format!("[-{progid_key}]\r\n\r\n"));

        for ext in &self.supported_extensions {
            let open_with_list_key =
                format!(r"HKEY_CURRENT_USER\Software\Classes\{ext}\OpenWithList\{APP_EXE_NAME}");
            let open_with_progids_key =
                format!(r"HKEY_CURRENT_USER\Software\Classes\{ext}\OpenWithProgids");

            script.push_str(&format!("[-{open_with_list_key}]\r\n"));
            script.push_str(&format!("[{open_with_progids_key}]\r\n"));
            script.push_str(&format!("\"{PROGID_NAME}\"=-\r\n\r\n"));
        }

        Ok(script)
    }

    /// Applies registry additions to the system.
    pub fn apply_registrations(&self) -> Result<(), RegistryError> {
        let commands = self.generate_reg_add_commands()?;
        for cmd in &commands {
            execute_reg_command(cmd)?;
        }
        Ok(())
    }

    /// Removes registry entries from the system.
    pub fn apply_unregistrations(&self) -> Result<(), RegistryError> {
        let commands = self.generate_unregister_commands()?;
        for cmd in &commands {
            execute_reg_command(cmd)?;
        }
        Ok(())
    }
}

/// Executes a registry command using `reg.exe` on Windows, or provides fallback/mock on other platforms.
fn execute_reg_command(cmd: &RegistryCommand) -> Result<(), RegistryError> {
    #[cfg(windows)]
    {
        let output = std::process::Command::new(&cmd.program)
            .args(&cmd.args)
            .output()?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            return Err(RegistryError::ExecutionFailed(
                cmd.to_command_line(),
                stderr,
            ));
        }
    }

    #[cfg(not(windows))]
    {
        tracing::debug!(
            "Mocking registry command on non-windows platform: {}",
            cmd.to_command_line()
        );
    }

    Ok(())
}
