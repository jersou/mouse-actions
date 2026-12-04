use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use ksni::blocking::TrayMethods;
use log::{error, info, warn};

/// What the tray shows for a given pause state (pure, unit-tested).
#[derive(Debug, PartialEq)]
pub struct TrayView {
    pub icon_name: &'static str,
    pub toggle_label: &'static str,
    pub tooltip: &'static str,
}

pub fn tray_view(paused: bool) -> TrayView {
    if paused {
        TrayView {
            icon_name: "media-playback-pause-symbolic",
            toggle_label: "Resume gestures",
            tooltip: "Mouse Actions: paused",
        }
    } else {
        TrayView {
            icon_name: "input-mouse-symbolic",
            toggle_label: "Pause gestures",
            tooltip: "Mouse Actions: active",
        }
    }
}

struct MouseActionsTray {
    paused: Arc<AtomicBool>,
    config_path: PathBuf,
}

impl MouseActionsTray {
    fn view(&self) -> TrayView {
        tray_view(self.paused.load(Ordering::Relaxed))
    }

    fn toggle(&mut self) {
        let paused = !self.paused.load(Ordering::Relaxed);
        self.paused.store(paused, Ordering::Relaxed);
        info!("tray: gestures {}", if paused { "paused" } else { "resumed" });
    }
}

fn spawn_detached(program: &str, args: &[&str]) {
    if let Err(e) = Command::new(program).args(args).spawn() {
        error!("tray: unable to run {program}: {e}");
    }
}

impl ksni::Tray for MouseActionsTray {
    fn id(&self) -> String {
        "mouse-actions".into()
    }
    fn title(&self) -> String {
        "Mouse Actions".into()
    }
    fn icon_name(&self) -> String {
        self.view().icon_name.into()
    }
    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: self.view().tooltip.into(),
            ..Default::default()
        }
    }
    /// left click toggles pause
    fn activate(&mut self, _x: i32, _y: i32) {
        self.toggle();
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::*;
        let config_path = self.config_path.to_string_lossy().to_string();
        vec![
            StandardItem {
                label: self.view().toggle_label.into(),
                activate: Box::new(|this: &mut Self| this.toggle()),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Open config editor".into(),
                icon_name: "preferences-system-symbolic".into(),
                activate: Box::new(|_| spawn_detached("mouse-actions-gui", &["show-gui"])),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Edit config file".into(),
                icon_name: "text-editor-symbolic".into(),
                activate: Box::new(move |_| spawn_detached("xdg-open", &[&config_path])),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Quit".into(),
                icon_name: "application-exit-symbolic".into(),
                activate: Box::new(|_| std::process::exit(0)),
                ..Default::default()
            }
            .into(),
        ]
    }
}

/// Start the StatusNotifierItem tray. Failure (no D-Bus / no tray host) is not fatal.
pub fn spawn_tray(paused: Arc<AtomicBool>, config_path: PathBuf) {
    let tray = MouseActionsTray { paused, config_path };
    match tray.spawn() {
        Ok(handle) => {
            info!("tray icon started");
            // keep the D-Bus service alive for the whole process
            std::mem::forget(handle);
        }
        Err(e) => warn!("tray icon unavailable: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use crate::args::Args;
    use crate::tray::tray_view;

    #[test]
    fn test_tray_view_active() {
        let view = tray_view(false);
        assert_eq!(view.icon_name, "input-mouse-symbolic");
        assert_eq!(view.toggle_label, "Pause gestures");
        assert_eq!(view.tooltip, "Mouse Actions: active");
    }

    #[test]
    fn test_tray_view_paused() {
        let view = tray_view(true);
        assert_eq!(view.icon_name, "media-playback-pause-symbolic");
        assert_eq!(view.toggle_label, "Resume gestures");
        assert_eq!(view.tooltip, "Mouse Actions: paused");
    }

    #[test]
    fn test_no_tray_arg() {
        assert!(!Args::parse_from(["mouse-actions", "start"]).no_tray);
        assert!(Args::parse_from(["mouse-actions", "--no-tray", "start"]).no_tray);
    }
}
