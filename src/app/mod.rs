//! 应用层：生命周期、窗口编排、配置、自启、单实例。

pub mod autostart;
pub mod cli;
pub mod clipboard_history;
pub mod config;
pub mod displays;
pub mod game_mode;
pub mod guard;
pub mod lifecycle;
pub mod orchestrator;
pub mod settings_window;
pub mod single_instance;
pub mod snapshots;
pub mod theme;
pub mod tray_ui;
pub mod uninstall;
pub mod update;
pub mod wizard;
