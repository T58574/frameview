//! Windows shell integration and crash diagnostic subsystem for BecomeImage.

pub mod crash;
pub mod print;
pub mod registry;
pub mod tray;

pub use crash::{
    CrashError, CrashReport, SystemEnvironment, copy_to_clipboard, install_panic_hook,
    show_native_crash_dialog,
};
pub use print::{
    PrintError, PrintMethod, PrintWizardCommand, default_command_runner, format_print_command,
    format_rundll32_command, format_shellexecute_command, invoke_print_wizard,
    invoke_print_wizard_with_runner,
};
pub use registry::{
    APP_EXE_NAME, DEFAULT_APP_NAME, DEFAULT_COMPANY_NAME, DEFAULT_SUPPORTED_EXTENSIONS,
    FileAssociationManager, HKCU_APPLICATIONS_ROOT, HKCU_CLASSES_ROOT, PROGID_DESCRIPTION,
    PROGID_NAME, RegistryCommand, RegistryEntry, RegistryError, RegistryValueType,
    validate_hkcu_only,
};
pub use tray::{TrayCommand, TrayConfig, TrayEvent, TrayManager, TrayMenuItem};

/// Launches the media file in Windows default system player (e.g. Media Player / VLC).
pub fn open_in_default_player(path: &std::path::Path) -> Result<(), std::io::Error> {
    #[cfg(windows)]
    {
        let mut child = std::process::Command::new("powershell.exe")
            .args(&[
                "-NoProfile",
                "-WindowStyle",
                "Hidden",
                "-Command",
                &format!("Start-Process -FilePath '{}'", path.to_string_lossy()),
            ])
            .spawn()?;
        let _ = child.id();
    }
    #[cfg(not(windows))]
    {
        tracing::info!("Mock opening media in default player: {}", path.display());
        let _ = path;
    }
    Ok(())
}
