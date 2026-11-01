//! Crash diagnostic subsystem and global panic hook installer.
//!
//! Captures panic information, stack backtraces, and system environment,
//! writes structured reports to `crash_reports/` next to the executable,
//! copies diagnostic summaries to the clipboard, and triggers native error alerts.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CrashError {
    #[error("IO error handling crash dump: {0}")]
    Io(#[from] std::io::Error),
    #[error("Clipboard interaction error: {0}")]
    Clipboard(String),
}

/// System environment snapshot captured at the time of crash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemEnvironment {
    pub os_name: String,
    pub target_arch: String,
    pub app_version: String,
    pub current_dir: String,
    pub exe_path: String,
    pub env_vars: Vec<(String, String)>,
}

impl SystemEnvironment {
    /// Captures the current runtime environment, filtering out sensitive secrets.
    pub fn capture() -> Self {
        let current_dir = std::env::current_dir()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| "unknown".to_string());

        let exe_path = std::env::current_exe()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| "unknown".to_string());

        let mut env_vars = Vec::new();
        for (k, v) in std::env::vars() {
            let upper = k.to_ascii_uppercase();
            // Filter out credentials, keys, and tokens
            if upper.contains("KEY")
                || upper.contains("TOKEN")
                || upper.contains("SECRET")
                || upper.contains("PASS")
                || upper.contains("AUTH")
            {
                continue;
            }
            if upper.starts_with("RUST_")
                || upper == "OS"
                || upper == "PROCESSOR_ARCHITECTURE"
                || upper == "NUMBER_OF_PROCESSORS"
                || upper == "TEMP"
                || upper == "TMP"
                || upper == "PATH"
            {
                env_vars.push((k, v));
            }
        }
        env_vars.sort_by(|a, b| a.0.cmp(&b.0));

        Self {
            os_name: std::env::consts::OS.to_string(),
            target_arch: std::env::consts::ARCH.to_string(),
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            current_dir,
            exe_path,
            env_vars,
        }
    }
}

/// A structured crash report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrashReport {
    pub timestamp_rfc3339: String,
    pub timestamp_compact: String,
    pub panic_message: String,
    pub panic_location: String,
    pub backtrace: String,
    pub environment: SystemEnvironment,
}

impl CrashReport {
    /// Creates a report with the current time.
    pub fn now(
        panic_message: String,
        panic_location: String,
        backtrace: String,
        environment: SystemEnvironment,
    ) -> Self {
        let (rfc3339, compact) = current_utc_timestamps();
        Self {
            timestamp_rfc3339: rfc3339,
            timestamp_compact: compact,
            panic_message,
            panic_location,
            backtrace,
            environment,
        }
    }

    /// Creates a report with fixed timestamps (useful for deterministic tests).
    pub fn with_timestamp(
        timestamp_rfc3339: String,
        timestamp_compact: String,
        panic_message: String,
        panic_location: String,
        backtrace: String,
        environment: SystemEnvironment,
    ) -> Self {
        Self {
            timestamp_rfc3339,
            timestamp_compact,
            panic_message,
            panic_location,
            backtrace,
            environment,
        }
    }

    /// Generates a standardized log filename: `crash_<YYYYMMDD_HHMMSS>.log`.
    pub fn generate_filename(&self) -> String {
        format!("crash_{}.log", self.timestamp_compact)
    }

    /// Formats the detailed diagnostic report as human-readable text.
    pub fn format_detailed_report(&self) -> String {
        let mut report = String::new();
        report.push_str("================================================================================\n");
        report.push_str("BECOMEIMAGE CRASH DIAGNOSTIC REPORT\n");
        report.push_str("================================================================================\n");
        report.push_str(&format!("Timestamp:    {}\n", self.timestamp_rfc3339));
        report.push_str(&format!("App Version:  {}\n", self.environment.app_version));
        report.push_str(&format!(
            "OS / Arch:    {} ({})\n",
            self.environment.os_name, self.environment.target_arch
        ));
        report.push_str(&format!("Executable:   {}\n", self.environment.exe_path));
        report.push_str(&format!("Working Dir:  {}\n", self.environment.current_dir));
        report.push_str("\nPANIC DETAILS:\n");
        report.push_str("--------------------------------------------------------------------------------\n");
        report.push_str(&format!("Location:     {}\n", self.panic_location));
        report.push_str(&format!("Message:      {}\n", self.panic_message));
        report.push_str("\nENVIRONMENT:\n");
        report.push_str("--------------------------------------------------------------------------------\n");
        for (k, v) in &self.environment.env_vars {
            report.push_str(&format!("{k}={v}\n"));
        }
        report.push_str("\nSTACK BACKTRACE:\n");
        report.push_str("--------------------------------------------------------------------------------\n");
        if self.backtrace.trim().is_empty() {
            report.push_str("<no backtrace available; set RUST_BACKTRACE=1>\n");
        } else {
            report.push_str(&self.backtrace);
            if !self.backtrace.ends_with('\n') {
                report.push('\n');
            }
        }
        report.push_str("================================================================================\n");
        report
    }

    /// Formats a concise one-liner summary suitable for Windows clipboard copy.
    pub fn format_clipboard_summary(&self) -> String {
        format!(
            "[BecomeImage Crash] v{} ({}-{}) at {}: {}",
            self.environment.app_version,
            self.environment.os_name,
            self.environment.target_arch,
            self.panic_location,
            self.panic_message
        )
    }

    /// Writes the formatted detailed crash report to the specified directory.
    pub fn write_to_dir(&self, dir: &Path) -> Result<PathBuf, CrashError> {
        std::fs::create_dir_all(dir)?;
        let file_path = dir.join(self.generate_filename());
        std::fs::write(&file_path, self.format_detailed_report())?;
        Ok(file_path)
    }
}

/// Copies diagnostic summary string to the system clipboard.
pub fn copy_to_clipboard(summary: &str) -> Result<(), CrashError> {
    #[cfg(windows)]
    {
        let escaped = summary.replace('\'', "''");
        let cmd = format!("Set-Clipboard -Value '{}'", escaped);
        let _ = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &cmd])
            .output();
    }

    #[cfg(not(windows))]
    {
        tracing::info!("Emulating clipboard copy: {}", summary);
    }

    Ok(())
}

/// Displays a native Win32 error dialog or logs on non-Windows platforms.
pub fn show_native_crash_dialog(report_file: &Path, summary: &str) {
    #[cfg(windows)]
    {
        let text = format!(
            "{summary}\n\nA crash log was saved to:\n{}\n\nSummary has been copied to clipboard.",
            report_file.display()
        );
        let escaped = text.replace('\'', "''");
        let ps_cmd = format!(
            "Add-Type -AssemblyName PresentationFramework; [System.Windows.MessageBox]::Show('{}', 'BecomeImage Crash', 'OK', 'Error')",
            escaped
        );
        let _ = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps_cmd])
            .status();
    }

    #[cfg(not(windows))]
    {
        tracing::error!(
            "Native Crash Dialog (mock): {}\nReport file: {}",
            summary,
            report_file.display()
        );
    }
}

/// Installs the global panic hook.
pub fn install_panic_hook(custom_reports_dir: Option<PathBuf>) {
    let reports_dir = custom_reports_dir.unwrap_or_else(|| {
        becomeimage_core::PortablePaths::discover_portable().crash_reports_dir
    });

    let prev_hook = std::panic::take_hook();

    std::panic::set_hook(Box::new(move |panic_info| {
        let payload = panic_info.payload();
        let message = if let Some(s) = payload.downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = payload.downcast_ref::<String>() {
            s.clone()
        } else {
            "Unknown panic payload".to_string()
        };

        let location = panic_info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown location".to_string());

        let backtrace = std::backtrace::Backtrace::capture().to_string();
        let environment = SystemEnvironment::capture();

        let report = CrashReport::now(message, location, backtrace, environment);

        let written_path = report.write_to_dir(&reports_dir).ok();
        let summary = report.format_clipboard_summary();

        let _ = copy_to_clipboard(&summary);

        if let Some(ref path) = written_path {
            show_native_crash_dialog(path, &summary);
            eprintln!("\n*** BecomeImage Crash Diagnostic Report ***");
            eprintln!("Saved to: {}", path.display());
            eprintln!("Summary:  {}\n", summary);
        } else {
            eprintln!("\n*** BecomeImage Crash ***\n{}\n", summary);
        }

        prev_hook(panic_info);
    }));
}

/// Helper function to convert system time to (RFC3339, Compact) UTC string formats.
fn current_utc_timestamps() -> (String, String) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let (year, month, day, hour, min, sec) = timestamp_to_utc_parts(now);
    let rfc3339 = format!("{year:04}-{month:02}-{day:02}T{hour:02}:{min:02}:{sec:02}Z");
    let compact = format!("{year:04}{month:02}{day:02}_{hour:02}{min:02}{sec:02}");
    (rfc3339, compact)
}

fn timestamp_to_utc_parts(secs: u64) -> (u32, u32, u32, u32, u32, u32) {
    let sec = (secs % 60) as u32;
    let min = ((secs / 60) % 60) as u32;
    let hour = ((secs / 3600) % 24) as u32;
    let mut days = (secs / 86400) as i64;

    let mut year = 1970;
    loop {
        let leap = is_leap_year(year);
        let days_in_year = if leap { 366 } else { 365 };
        if days < days_in_year {
            break;
        }
        days -= days_in_year;
        year += 1;
    }

    let leap = is_leap_year(year);
    let days_in_months: [i64; 12] = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];

    let mut month = 1;
    for &dim in &days_in_months {
        if days < dim {
            break;
        }
        days -= dim;
        month += 1;
    }

    let day = (days + 1) as u32;
    (year as u32, month, day, hour, min, sec)
}

const fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}
