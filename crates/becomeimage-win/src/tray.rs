//! System tray command definitions, event routing, and state manager.
//!
//! Provides support for minimize-to-tray on close, left-click / double-click window restore,
//! context menu actions (Show, Settings, Exit), and auto-restore on secondary launch.

use std::path::PathBuf;

/// Commands triggered from the system tray or window state transitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrayCommand {
    MinimizeToTray,
    RestoreWindow,
    OpenSettings,
    ExitApp,
}

/// Events emitted by system tray icon interactions or window lifecycle events.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayEvent {
    LeftClick,
    DoubleClick,
    RightClick,
    MenuItemClick(TrayCommand),
    WindowMinimizeRequested,
    WindowCloseRequested,
    RelaunchRequested,
}

/// A context menu item in the system tray menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayMenuItem {
    pub id: &'static str,
    pub label: String,
    pub command: TrayCommand,
    pub enabled: bool,
}

impl TrayMenuItem {
    pub const fn new(
        id: &'static str,
        label: String,
        command: TrayCommand,
        enabled: bool,
    ) -> Self {
        Self {
            id,
            label,
            command,
            enabled,
        }
    }
}

/// Configuration options for the system tray icon behavior.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayConfig {
    pub tooltip: String,
    pub minimize_to_tray_on_close: bool,
    pub auto_restore_on_relaunch: bool,
    pub icon_path: Option<PathBuf>,
}

impl Default for TrayConfig {
    fn default() -> Self {
        Self {
            tooltip: "BecomeImage - High Performance Media Viewer".to_string(),
            minimize_to_tray_on_close: true,
            auto_restore_on_relaunch: true,
            icon_path: None,
        }
    }
}

/// System tray state machine and event router.
#[derive(Debug, Clone)]
pub struct TrayManager {
    config: TrayConfig,
    is_window_visible: bool,
    is_tray_icon_active: bool,
    menu_items: Vec<TrayMenuItem>,
}

impl TrayManager {
    pub fn new(config: TrayConfig) -> Self {
        let menu_items = Self::default_menu();
        Self {
            config,
            is_window_visible: true,
            is_tray_icon_active: true,
            menu_items,
        }
    }

    /// Constructs the canonical default context menu: Show, Settings, Exit.
    pub fn default_menu() -> Vec<TrayMenuItem> {
        vec![
            TrayMenuItem {
                id: "show",
                label: "Show BecomeImage".to_string(),
                command: TrayCommand::RestoreWindow,
                enabled: true,
            },
            TrayMenuItem {
                id: "settings",
                label: "Settings".to_string(),
                command: TrayCommand::OpenSettings,
                enabled: true,
            },
            TrayMenuItem {
                id: "exit",
                label: "Exit".to_string(),
                command: TrayCommand::ExitApp,
                enabled: true,
            },
        ]
    }

    pub fn config(&self) -> &TrayConfig {
        &self.config
    }

    pub fn menu_items(&self) -> &[TrayMenuItem] {
        &self.menu_items
    }

    pub fn is_window_visible(&self) -> bool {
        self.is_window_visible
    }

    pub fn is_minimized_to_tray(&self) -> bool {
        !self.is_window_visible && self.is_tray_icon_active
    }

    pub fn set_window_visible(&mut self, visible: bool) {
        self.is_window_visible = visible;
    }

    pub fn set_tray_icon_active(&mut self, active: bool) {
        self.is_tray_icon_active = active;
    }

    /// Processes incoming events and returns an executable action if applicable.
    pub fn handle_event(&mut self, event: TrayEvent) -> Option<TrayCommand> {
        match event {
            TrayEvent::LeftClick | TrayEvent::DoubleClick => {
                self.is_window_visible = true;
                Some(TrayCommand::RestoreWindow)
            }
            TrayEvent::WindowMinimizeRequested => {
                self.is_window_visible = false;
                Some(TrayCommand::MinimizeToTray)
            }
            TrayEvent::WindowCloseRequested => {
                if self.config.minimize_to_tray_on_close {
                    self.is_window_visible = false;
                    Some(TrayCommand::MinimizeToTray)
                } else {
                    Some(TrayCommand::ExitApp)
                }
            }
            TrayEvent::RelaunchRequested => {
                if self.config.auto_restore_on_relaunch {
                    self.is_window_visible = true;
                    Some(TrayCommand::RestoreWindow)
                } else {
                    None
                }
            }
            TrayEvent::MenuItemClick(cmd) => {
                match cmd {
                    TrayCommand::RestoreWindow => {
                        self.is_window_visible = true;
                    }
                    TrayCommand::MinimizeToTray => {
                        self.is_window_visible = false;
                    }
                    TrayCommand::OpenSettings | TrayCommand::ExitApp => {}
                }
                Some(cmd)
            }
            TrayEvent::RightClick => {
                // UI renders the context menu in response to right click
                None
            }
        }
    }
}
