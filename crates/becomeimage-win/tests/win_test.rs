use std::path::{Path, PathBuf};
use tempfile::tempdir;

use becomeimage_win::{
    CrashReport, FileAssociationManager, PrintError, PrintMethod, RegistryError, SystemEnvironment,
    TrayCommand, TrayConfig, TrayEvent, TrayManager, copy_to_clipboard, format_print_command,
    format_rundll32_command, format_shellexecute_command, invoke_print_wizard,
    invoke_print_wizard_with_runner, validate_hkcu_only,
};

#[test]
fn test_registry_entries_and_commands_hkcu_only() {
    let exe_path = PathBuf::from(r"C:\Program Files\BecomeImage\becomeimage.exe");
    let manager = FileAssociationManager::new(&exe_path);

    let entries = manager
        .generate_registration_entries()
        .expect("Failed to generate entries");
    assert!(!entries.is_empty());

    // Verify all keys are strictly under HKCU and never HKLM
    for entry in &entries {
        assert!(
            entry.key.starts_with(r"HKCU\Software\Classes"),
            "Key must start with HKCU\\Software\\Classes, got: {}",
            entry.key
        );
        assert!(
            !entry.key.to_ascii_uppercase().contains("HKLM"),
            "Entry must not contain HKLM: {}",
            entry.key
        );
        assert!(
            !entry.key.to_ascii_uppercase().contains("HKEY_LOCAL_MACHINE"),
            "Entry must not contain HKEY_LOCAL_MACHINE: {}",
            entry.key
        );
    }

    // Verify commands
    let commands = manager
        .generate_reg_add_commands()
        .expect("Failed to generate commands");
    assert!(!commands.is_empty());

    for cmd in &commands {
        let cmd_str = cmd.to_command_line();
        assert!(
            cmd_str.contains("HKCU"),
            "Command line must target HKCU: {cmd_str}"
        );
        assert!(
            !cmd_str.to_ascii_uppercase().contains("HKLM"),
            "Command line must not touch HKLM: {cmd_str}"
        );
        assert!(
            !cmd_str.to_ascii_uppercase().contains("HKEY_LOCAL_MACHINE"),
            "Command line must not touch HKEY_LOCAL_MACHINE: {cmd_str}"
        );
    }

    // Verify .reg file output
    let reg_file = manager
        .generate_reg_file()
        .expect("Failed to generate .reg file");
    assert!(reg_file.contains("Windows Registry Editor Version 5.00"));
    assert!(reg_file.contains(r"[HKEY_CURRENT_USER\Software\Classes\Applications\becomeimage.exe]"));
    assert!(reg_file.contains(r"[HKEY_CURRENT_USER\Software\Classes\BecomeImage.Media]"));
    assert!(reg_file.contains(r"[HKEY_CURRENT_USER\Software\Classes\.jpg\OpenWithProgids]"));
    assert!(reg_file.contains(r"[HKEY_CURRENT_USER\Software\Classes\.png\OpenWithProgids]"));
    assert!(reg_file.contains(r"[HKEY_CURRENT_USER\Software\Classes\.webp\OpenWithProgids]"));
    assert!(reg_file.contains(r"[HKEY_CURRENT_USER\Software\Classes\.jxl\OpenWithProgids]"));
    assert!(reg_file.contains(r"[HKEY_CURRENT_USER\Software\Classes\.avif\OpenWithProgids]"));
    assert!(reg_file.contains(r"[HKEY_CURRENT_USER\Software\Classes\.mp4\OpenWithProgids]"));
    assert!(reg_file.contains(r"[HKEY_CURRENT_USER\Software\Classes\.mkv\OpenWithProgids]"));
    assert!(!reg_file.contains("HKEY_LOCAL_MACHINE"));
}

#[test]
fn test_registry_clean_unregister_commands() {
    let exe_path = PathBuf::from(r"C:\Program Files\BecomeImage\becomeimage.exe");
    let manager = FileAssociationManager::new(&exe_path);

    let unreg_commands = manager
        .generate_unregister_commands()
        .expect("Failed to generate unregister commands");
    assert!(!unreg_commands.is_empty());

    for cmd in &unreg_commands {
        let cmd_line = cmd.to_command_line();
        assert!(cmd_line.starts_with("reg delete"));
        assert!(
            cmd_line.contains("HKCU"),
            "Unregister command must target HKCU: {cmd_line}"
        );
        assert!(
            !cmd_line.to_ascii_uppercase().contains("HKLM"),
            "Unregister command must not target HKLM: {cmd_line}"
        );
    }

    // Verify that primary keys are deleted
    let cmd_strings: Vec<String> = unreg_commands.iter().map(|c| c.to_command_line()).collect();
    assert!(cmd_strings.iter().any(|c| c.contains(r"Applications\becomeimage.exe")));
    assert!(cmd_strings.iter().any(|c| c.contains(r"BecomeImage.Media")));
    assert!(cmd_strings.iter().any(|c| c.contains(r"\.jpg\OpenWithList\becomeimage.exe")));
    assert!(cmd_strings.iter().any(|c| c.contains(r"\.jpg\OpenWithProgids") && c.contains("BecomeImage.Media")));

    // Test unregister .reg file
    let unreg_file = manager
        .generate_unregister_reg_file()
        .expect("Failed to generate unregister .reg file");
    assert!(unreg_file.contains("Windows Registry Editor Version 5.00"));
    assert!(unreg_file.contains(r"[-HKEY_CURRENT_USER\Software\Classes\Applications\becomeimage.exe]"));
    assert!(unreg_file.contains(r"[-HKEY_CURRENT_USER\Software\Classes\BecomeImage.Media]"));
    assert!(unreg_file.contains(r"[-HKEY_CURRENT_USER\Software\Classes\.jpg\OpenWithList\becomeimage.exe]"));
    assert!(unreg_file.contains(r#""BecomeImage.Media"=-"#));
    assert!(!unreg_file.contains("HKEY_LOCAL_MACHINE"));
}

#[test]
fn test_registry_security_guard_rejects_hklm() {
    assert!(validate_hkcu_only(r"HKCU\Software\Classes").is_ok());
    assert!(validate_hkcu_only(r"HKEY_CURRENT_USER\Software\Classes").is_ok());

    match validate_hkcu_only(r"HKLM\Software\Classes") {
        Err(RegistryError::SecurityViolation(msg)) => {
            assert!(msg.contains("elevation") || msg.contains("HKCU"));
        }
        other => panic!("Expected SecurityViolation for HKLM, got: {:?}", other),
    }

    match validate_hkcu_only(r"HKEY_LOCAL_MACHINE\Software\Classes") {
        Err(RegistryError::SecurityViolation(msg)) => {
            assert!(msg.contains("elevation") || msg.contains("HKCU"));
        }
        other => panic!("Expected SecurityViolation for HKEY_LOCAL_MACHINE, got: {:?}", other),
    }

    match validate_hkcu_only(r"HKCR\.jpg") {
        Err(RegistryError::SecurityViolation(msg)) => {
            assert!(msg.contains("HKCU"));
        }
        other => panic!("Expected SecurityViolation for HKCR, got: {:?}", other),
    }
}

#[test]
fn test_registry_custom_extensions() {
    let exe = PathBuf::from(r"C:\bin\becomeimage.exe");
    let manager = FileAssociationManager::new(exe).with_extensions(vec![
        "raw".into(),
        ".cr2".into(),
        "nef".into(),
    ]);

    assert_eq!(manager.supported_extensions, vec![".raw", ".cr2", ".nef"]);
    let entries = manager.generate_registration_entries().unwrap();

    // Verify .raw, .cr2, .nef are present
    assert!(entries.iter().any(|e| e.key.contains(".raw")));
    assert!(entries.iter().any(|e| e.key.contains(".cr2")));
    assert!(entries.iter().any(|e| e.key.contains(".nef")));
    // Verify default .png is NOT present in custom extension list
    assert!(!entries.iter().any(|e| e.key.contains(".png")));
}

#[test]
fn test_tray_manager_event_handling_and_lifecycle() {
    let config = TrayConfig {
        tooltip: "Test Viewer".into(),
        minimize_to_tray_on_close: true,
        auto_restore_on_relaunch: true,
        icon_path: None,
    };
    let mut tray = TrayManager::new(config);

    assert!(tray.is_window_visible());
    assert!(!tray.is_minimized_to_tray());

    // Window minimize event
    let cmd = tray.handle_event(TrayEvent::WindowMinimizeRequested);
    assert_eq!(cmd, Some(TrayCommand::MinimizeToTray));
    assert!(!tray.is_window_visible());
    assert!(tray.is_minimized_to_tray());

    // Left click restores window
    let cmd = tray.handle_event(TrayEvent::LeftClick);
    assert_eq!(cmd, Some(TrayCommand::RestoreWindow));
    assert!(tray.is_window_visible());
    assert!(!tray.is_minimized_to_tray());

    // Window close event when minimize_to_tray_on_close is true
    let cmd = tray.handle_event(TrayEvent::WindowCloseRequested);
    assert_eq!(cmd, Some(TrayCommand::MinimizeToTray));
    assert!(!tray.is_window_visible());

    // Double click restores window
    let cmd = tray.handle_event(TrayEvent::DoubleClick);
    assert_eq!(cmd, Some(TrayCommand::RestoreWindow));
    assert!(tray.is_window_visible());

    // Secondary app launch triggers auto-restore
    tray.set_window_visible(false);
    let cmd = tray.handle_event(TrayEvent::RelaunchRequested);
    assert_eq!(cmd, Some(TrayCommand::RestoreWindow));
    assert!(tray.is_window_visible());

    // Menu item clicks
    let cmd = tray.handle_event(TrayEvent::MenuItemClick(TrayCommand::OpenSettings));
    assert_eq!(cmd, Some(TrayCommand::OpenSettings));

    let cmd = tray.handle_event(TrayEvent::MenuItemClick(TrayCommand::ExitApp));
    assert_eq!(cmd, Some(TrayCommand::ExitApp));

    // Right click emits no command (triggers menu rendering)
    let cmd = tray.handle_event(TrayEvent::RightClick);
    assert_eq!(cmd, None);

    // Verify default menu items
    let menu = tray.menu_items();
    assert_eq!(menu.len(), 3);
    assert_eq!(menu[0].command, TrayCommand::RestoreWindow);
    assert_eq!(menu[1].command, TrayCommand::OpenSettings);
    assert_eq!(menu[2].command, TrayCommand::ExitApp);
}

#[test]
fn test_tray_close_without_minimize_to_tray() {
    let config = TrayConfig {
        tooltip: "Exit on close".into(),
        minimize_to_tray_on_close: false,
        auto_restore_on_relaunch: false,
        icon_path: None,
    };
    let mut tray = TrayManager::new(config);

    let cmd = tray.handle_event(TrayEvent::WindowCloseRequested);
    assert_eq!(cmd, Some(TrayCommand::ExitApp));
}

#[test]
fn test_print_wizard_command_formatting() {
    let img_path = Path::new(r"C:\Photos\sample.jpg");

    // Rundll32 without explicit printer
    let cmd1 = format_rundll32_command(img_path, None);
    assert_eq!(cmd1.method, PrintMethod::Rundll32);
    assert_eq!(cmd1.executable, "rundll32.exe");
    assert_eq!(cmd1.arguments.len(), 2);
    assert_eq!(cmd1.arguments[0], "shimgvw.dll,ImageView_PrintTo");
    assert_eq!(cmd1.arguments[1], r"C:\Photos\sample.jpg");
    assert_eq!(cmd1.printer_name, None);

    // Rundll32 with explicit printer
    let cmd2 = format_rundll32_command(img_path, Some("HP-OfficeJet-Pro"));
    assert_eq!(cmd2.method, PrintMethod::Rundll32);
    assert_eq!(cmd2.arguments.len(), 4);
    assert_eq!(cmd2.arguments[0], "shimgvw.dll,ImageView_PrintTo");
    assert_eq!(cmd2.arguments[1], "/pt");
    assert_eq!(cmd2.arguments[2], r"C:\Photos\sample.jpg");
    assert_eq!(cmd2.arguments[3], "HP-OfficeJet-Pro");
    assert_eq!(cmd2.printer_name, Some("HP-OfficeJet-Pro".into()));

    // ShellExecute / PowerShell print
    let cmd3 = format_shellexecute_command(img_path, None);
    assert_eq!(cmd3.method, PrintMethod::ShellExecute);
    assert_eq!(cmd3.executable, "powershell.exe");
    assert!(cmd3.arguments.iter().any(|a| a.contains("-Verb Print")));

    let cmd4 = format_shellexecute_command(img_path, Some("Brother-MFC"));
    assert_eq!(cmd4.method, PrintMethod::ShellExecute);
    assert!(cmd4.arguments.iter().any(|a| a.contains("-Verb PrintTo")));
    assert!(cmd4.arguments.iter().any(|a| a.contains("Brother-MFC")));

    // Dispatcher
    let cmd5 = format_print_command(img_path, None, PrintMethod::Rundll32);
    assert_eq!(cmd5.method, PrintMethod::Rundll32);

    // Invocation with non-existent file must safely return FileNotFound across all platforms
    let invoke_res = invoke_print_wizard(&cmd1);
    assert!(matches!(invoke_res, Err(PrintError::FileNotFound(_))));

    // Invocation with existing file using test runner mock
    let temp_file = tempfile::NamedTempFile::new().expect("create temp file");
    let cmd_real = format_rundll32_command(temp_file.path(), None);
    let mut executed = false;
    let invoke_ok = invoke_print_wizard_with_runner(&cmd_real, |exe, args| {
        assert_eq!(exe, "rundll32.exe");
        assert_eq!(args[0], "shimgvw.dll,ImageView_PrintTo");
        assert_eq!(args[1], temp_file.path().to_string_lossy().as_ref());
        executed = true;
        Ok(())
    });
    assert!(invoke_ok.is_ok());
    assert!(executed);
}

#[test]
fn test_crash_report_formatter() {
    let env = SystemEnvironment {
        os_name: "windows".to_string(),
        target_arch: "x86_64".to_string(),
        app_version: "0.1.0".to_string(),
        current_dir: r"C:\BecomeImage".to_string(),
        exe_path: r"C:\BecomeImage\becomeimage.exe".to_string(),
        env_vars: vec![
            ("OS".to_string(), "Windows_NT".to_string()),
            ("PROCESSOR_ARCHITECTURE".to_string(), "AMD64".to_string()),
        ],
    };

    let report = CrashReport::with_timestamp(
        "2026-11-02T15:30:45Z".to_string(),
        "20261102_153045".to_string(),
        "assertion failed: `(left == right)`".to_string(),
        "src/codecs/decoder.rs:88:12".to_string(),
        "stack backtrace:\n   0: std::panicking::begin_panic\n   1: becomeimage_codecs::decode"
            .to_string(),
        env,
    );

    // Check filename
    assert_eq!(report.generate_filename(), "crash_20261102_153045.log");

    // Check clipboard summary
    let summary = report.format_clipboard_summary();
    assert_eq!(
        summary,
        "[BecomeImage Crash] v0.1.0 (windows-x86_64) at src/codecs/decoder.rs:88:12: assertion failed: `(left == right)`"
    );

    // Check detailed report
    let detailed = report.format_detailed_report();
    assert!(detailed.contains("BECOMEIMAGE CRASH DIAGNOSTIC REPORT"));
    assert!(detailed.contains("Timestamp:    2026-11-02T15:30:45Z"));
    assert!(detailed.contains("App Version:  0.1.0"));
    assert!(detailed.contains("OS / Arch:    windows (x86_64)"));
    assert!(detailed.contains("Location:     src/codecs/decoder.rs:88:12"));
    assert!(detailed.contains("Message:      assertion failed: `(left == right)`"));
    assert!(detailed.contains(r"Executable:   C:\BecomeImage\becomeimage.exe"));
    assert!(detailed.contains(r"Working Dir:  C:\BecomeImage"));
    assert!(detailed.contains("PROCESSOR_ARCHITECTURE=AMD64"));
    assert!(detailed.contains("becomeimage_codecs::decode"));
}

#[test]
fn test_crash_report_write_tempdir() {
    let temp_dir = tempdir().expect("Failed to create tempdir");
    let reports_dir = temp_dir.path().join("crash_reports");

    let env = SystemEnvironment::capture();
    let report = CrashReport::with_timestamp(
        "2026-11-02T16:00:00Z".to_string(),
        "20261102_160000".to_string(),
        "out of memory decoding 100MP RAW buffer".to_string(),
        "src/pipeline.rs:200:5".to_string(),
        "mock stack trace".to_string(),
        env,
    );

    let written_file = report
        .write_to_dir(&reports_dir)
        .expect("Failed to write crash report");
    assert!(written_file.exists());
    assert_eq!(
        written_file.file_name().unwrap(),
        "crash_20261102_160000.log"
    );

    let content = std::fs::read_to_string(&written_file).expect("Failed to read crash file");
    assert!(content.contains("BECOMEIMAGE CRASH DIAGNOSTIC REPORT"));
    assert!(content.contains("out of memory decoding 100MP RAW buffer"));
    assert!(content.contains("src/pipeline.rs:200:5"));
    assert!(content.contains("2026-11-02T16:00:00Z"));

    // Test clipboard mock function
    let copy_res = copy_to_clipboard(&report.format_clipboard_summary());
    assert!(copy_res.is_ok());
}

#[test]
fn test_environment_capture_security() {
    let env = SystemEnvironment::capture();
    assert!(!env.os_name.is_empty());
    assert!(!env.target_arch.is_empty());
    assert_eq!(env.app_version, env!("CARGO_PKG_VERSION"));

    // Check that sensitive env vars were stripped out
    for (key, _) in &env.env_vars {
        let upper = key.to_ascii_uppercase();
        assert!(!upper.contains("SECRET"));
        assert!(!upper.contains("TOKEN"));
        assert!(!upper.contains("PASSWORD"));
    }
}
