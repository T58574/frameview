//! Windows Print Wizard command formatter and invocation subsystem.
//!
//! Generates and launches standard Windows Photo Printing Wizard commands using
//! `rundll32.exe` (`shimgvw.dll,ImageView_PrintTo`) or `ShellExecute` `print`/`printto` verbs.

use std::path::{Path, PathBuf};
use thiserror::Error;

pub const RUNDLL32_EXE: &str = "rundll32.exe";
pub const SHIMGVW_DLL_PRINTTO: &str = "shimgvw.dll,ImageView_PrintTo";
pub const POWERSHELL_EXE: &str = "powershell.exe";

/// Print wizard invocation method.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrintMethod {
    /// Launches the Windows Photo Printing Wizard via rundll32 and shimgvw.dll.
    Rundll32,
    /// Triggers the OS print verb on the target media file via ShellExecute / PowerShell.
    ShellExecute,
}

/// A formatted print wizard command ready for execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrintWizardCommand {
    pub method: PrintMethod,
    pub executable: String,
    pub arguments: Vec<String>,
    pub target_file: PathBuf,
    pub printer_name: Option<String>,
}

impl PrintWizardCommand {
    /// Formats the command as a human-readable CLI string.
    pub fn to_command_line(&self) -> String {
        let quoted_args: Vec<String> = self
            .arguments
            .iter()
            .map(|arg| {
                if arg.contains(' ') || arg.contains('\\') {
                    format!("\"{}\"", arg)
                } else {
                    arg.clone()
                }
            })
            .collect();
        format!("{} {}", self.executable, quoted_args.join(" "))
    }
}

#[derive(Debug, Error)]
pub enum PrintError {
    #[error("Target file does not exist: {0}")]
    FileNotFound(PathBuf),
    #[error("Invalid target file path: {0}")]
    InvalidPath(String),
    #[error("Print wizard invocation failed: {0}")]
    ExecutionFailed(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

/// Formats a `rundll32` command targeting Windows Photo Printing Wizard (`shimgvw.dll,ImageView_PrintTo`).
pub fn format_rundll32_command(
    file_path: &Path,
    printer_name: Option<&str>,
) -> PrintWizardCommand {
    let file_str = file_path.to_string_lossy().to_string();
    let mut args = vec![SHIMGVW_DLL_PRINTTO.to_string()];

    if let Some(printer) = printer_name {
        args.push("/pt".to_string());
        args.push(file_str);
        args.push(printer.to_string());
    } else {
        args.push(file_str);
    }

    PrintWizardCommand {
        method: PrintMethod::Rundll32,
        executable: RUNDLL32_EXE.to_string(),
        arguments: args,
        target_file: file_path.to_path_buf(),
        printer_name: printer_name.map(str::to_string),
    }
}

/// Formats a `ShellExecute` print verb command (invoking Windows default print pipeline).
pub fn format_shellexecute_command(
    file_path: &Path,
    printer_name: Option<&str>,
) -> PrintWizardCommand {
    let file_str = file_path.to_string_lossy().to_string();

    let ps_script = if let Some(printer) = printer_name {
        format!(
            "Start-Process -FilePath '{file_str}' -Verb PrintTo -ArgumentList '{printer}'"
        )
    } else {
        format!("Start-Process -FilePath '{file_str}' -Verb Print")
    };

    let args = vec![
        "-NoProfile".to_string(),
        "-WindowStyle".to_string(),
        "Hidden".to_string(),
        "-Command".to_string(),
        ps_script,
    ];

    PrintWizardCommand {
        method: PrintMethod::ShellExecute,
        executable: POWERSHELL_EXE.to_string(),
        arguments: args,
        target_file: file_path.to_path_buf(),
        printer_name: printer_name.map(str::to_string),
    }
}

/// Formats a print command using the selected method.
pub fn format_print_command(
    file_path: &Path,
    printer_name: Option<&str>,
    method: PrintMethod,
) -> PrintWizardCommand {
    match method {
        PrintMethod::Rundll32 => format_rundll32_command(file_path, printer_name),
        PrintMethod::ShellExecute => format_shellexecute_command(file_path, printer_name),
    }
}

/// Default process runner for Windows print commands.
pub fn default_command_runner(executable: &str, args: &[String]) -> Result<(), PrintError> {
    #[cfg(windows)]
    {
        if std::env::var("BECOMEIMAGE_DRY_RUN").is_ok() {
            tracing::info!("Dry-run mode: skipping spawn of {}", executable);
            return Ok(());
        }

        let mut child = std::process::Command::new(executable)
            .args(args)
            .spawn()
            .map_err(|e| PrintError::ExecutionFailed(format!("Failed to spawn {}: {e}", executable)))?;

        // Detach process or do not block on the wizard
        let _ = child.id();
    }

    #[cfg(not(windows))]
    {
        tracing::info!(
            "Invoking Windows Print Wizard mock: {} {}",
            executable,
            args.join(" ")
        );
        let _ = (executable, args);
    }

    Ok(())
}

/// Launches the Windows Print Wizard using the default system runner.
pub fn invoke_print_wizard(cmd: &PrintWizardCommand) -> Result<(), PrintError> {
    invoke_print_wizard_with_runner(cmd, default_command_runner)
}

/// Launches the Windows Print Wizard with a custom process runner (useful for testing and mocking).
pub fn invoke_print_wizard_with_runner<F>(
    cmd: &PrintWizardCommand,
    runner: F,
) -> Result<(), PrintError>
where
    F: FnOnce(&str, &[String]) -> Result<(), PrintError>,
{
    if !cmd.target_file.exists() {
        return Err(PrintError::FileNotFound(cmd.target_file.clone()));
    }

    runner(&cmd.executable, &cmd.arguments)
}
