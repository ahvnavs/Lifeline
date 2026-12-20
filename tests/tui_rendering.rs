use lifeline_cli::tui::theme::ThemeKind;
use lifeline_cli::tui::{render_snapshot, Screen};
use std::fs;
use std::process::Command;
use tempfile::TempDir;

fn lifeline() -> Command {
    Command::new(env!("CARGO_BIN_EXE_lifeline"))
}

#[test]
fn tui_renders_all_screens_and_themes_without_panic() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path();

    // Uninitialized overview
    let uninit = render_snapshot(root, 80, 24, ThemeKind::Dark, Screen::Overview).unwrap();
    assert!(uninit.contains("not initialized"));
    assert!(!root.join(".lifeline").exists());

    // Initialize and create a checkpoint
    fs::write(root.join("hello.txt"), "world\n").unwrap();
    assert!(lifeline()
        .current_dir(root)
        .arg("init")
        .status()
        .unwrap()
        .success());
    assert!(lifeline()
        .current_dir(root)
        .args(["checkpoint", "First safe point"])
        .status()
        .unwrap()
        .success());

    for theme in [ThemeKind::Dark, ThemeKind::Light, ThemeKind::Monochrome] {
        for screen in Screen::ALL {
            let rendered = render_snapshot(root, 80, 24, theme, screen).unwrap();
            assert!(rendered.contains("LIFELINE"));
        }
    }

    let timeline = render_snapshot(root, 80, 24, ThemeKind::Dark, Screen::Timeline).unwrap();
    assert!(timeline.contains("First safe point"));

    let protection = render_snapshot(root, 80, 24, ThemeKind::Dark, Screen::Protection).unwrap();
    assert!(protection.contains("OS isolation unavailable"));

    // Narrow terminal shows resize message instead of panicking
    let narrow = render_snapshot(root, 30, 10, ThemeKind::Dark, Screen::Overview).unwrap();
    assert!(narrow.contains("Terminal too small"));
}

#[test]
fn cli_ui_snapshot_works_non_interactively() {
    let dir = TempDir::new().expect("tempdir");
    let out = lifeline()
        .current_dir(dir.path())
        .args(["ui", "--snapshot", "--theme", "mono"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("LIFELINE"));
    assert!(text.contains("not initialized"));
}
