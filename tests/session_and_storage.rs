use std::fs;
use std::process::Command;
use tempfile::TempDir;

fn lifeline() -> Command {
    Command::new(env!("CARGO_BIN_EXE_lifeline"))
}

#[cfg(unix)]
#[test]
fn run_session_wraps_command_and_preserves_exit_code() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path();
    fs::write(root.join("app.txt"), "before\n").unwrap();
    assert!(lifeline()
        .current_dir(root)
        .arg("init")
        .status()
        .unwrap()
        .success());

    // Successful run modifying app.txt and adding created.txt
    let run_out = lifeline()
        .current_dir(root)
        .env("LIFELINE_SECRET_TEST", "DO_NOT_LEAK")
        .args([
            "run",
            "--json",
            "sh",
            "-c",
            "echo after > app.txt && echo new > created.txt",
        ])
        .output()
        .unwrap();
    assert!(run_out.status.success());
    let sess: serde_json::Value = serde_json::from_slice(&run_out.stdout).unwrap();
    assert_eq!(sess["status"], "completed");
    assert_eq!(sess["files_added"], 1);
    assert_eq!(sess["files_modified"], 1);
    assert_eq!(sess["exit_code"], 0);
    // Secret env var must not appear in session record
    assert!(!String::from_utf8_lossy(&run_out.stdout).contains("DO_NOT_LEAK"));

    // List and inspect session
    let list_out = lifeline()
        .current_dir(root)
        .args(["sessions", "--json"])
        .output()
        .unwrap();
    assert!(list_out.status.success());
    let list: serde_json::Value = serde_json::from_slice(&list_out.stdout).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 1);

    let sess_id = sess["id"].as_str().unwrap();
    let show_out = lifeline()
        .current_dir(root)
        .args(["session", sess_id, "--json"])
        .output()
        .unwrap();
    assert!(show_out.status.success());

    // Failing child exits 7 and still captures final checkpoint
    let fail_out = lifeline()
        .current_dir(root)
        .args(["run", "--json", "sh", "-c", "exit 7"])
        .output()
        .unwrap();
    assert_eq!(fail_out.status.code(), Some(7));
    let fail_sess: serde_json::Value = serde_json::from_slice(&fail_out.stdout).unwrap();
    assert_eq!(fail_sess["status"], "failed");
    assert_eq!(fail_sess["exit_code"], 7);
    assert!(fail_sess["final_checkpoint"].is_string());
}

#[test]
fn storage_accounting_and_gc_dry_run_vs_apply() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path();
    fs::write(root.join("a.txt"), "hello\n").unwrap();
    assert!(lifeline()
        .current_dir(root)
        .arg("init")
        .status()
        .unwrap()
        .success());
    assert!(lifeline()
        .current_dir(root)
        .args(["checkpoint", "first"])
        .status()
        .unwrap()
        .success());

    // Plant an unreferenced orphaned blob with a valid 64-hex SHA-256 filename
    let orphan_digest = "0".repeat(64);
    let orphan_dir = root.join(".lifeline/store/blobs/00");
    fs::create_dir_all(&orphan_dir).unwrap();
    let orphan_path = orphan_dir.join(&orphan_digest);
    fs::write(&orphan_path, "orphan payload").unwrap();

    // Storage report detects 1 orphaned blob
    let st_out = lifeline()
        .current_dir(root)
        .args(["storage", "--json"])
        .output()
        .unwrap();
    assert!(st_out.status.success());
    let st: serde_json::Value = serde_json::from_slice(&st_out.stdout).unwrap();
    assert_eq!(st["orphaned_blob_count"], 1);

    // Dry run must NOT delete orphan
    let dry_out = lifeline()
        .current_dir(root)
        .args(["gc", "--json"])
        .output()
        .unwrap();
    assert!(dry_out.status.success());
    let dry: serde_json::Value = serde_json::from_slice(&dry_out.stdout).unwrap();
    assert_eq!(dry["applied"], false);
    assert_eq!(dry["orphaned_blobs"], 1);
    assert!(orphan_path.exists());

    // Apply deletes orphan and keeps referenced blob
    let apply_out = lifeline()
        .current_dir(root)
        .args(["gc", "--apply", "--json"])
        .output()
        .unwrap();
    assert!(apply_out.status.success());
    let applied: serde_json::Value = serde_json::from_slice(&apply_out.stdout).unwrap();
    assert_eq!(applied["deleted_blobs"], 1);
    assert!(!orphan_path.exists());
}

#[test]
fn watch_creates_checkpoint_on_change() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path();
    fs::write(root.join("note.txt"), "initial\n").unwrap();
    assert!(lifeline()
        .current_dir(root)
        .arg("init")
        .status()
        .unwrap()
        .success());

    let watch = lifeline()
        .current_dir(root)
        .args(["watch", "--interval", "1", "--max-ticks", "1"])
        .output()
        .unwrap();
    assert!(watch.status.success());
    assert!(String::from_utf8_lossy(&watch.stdout).contains("Watch checkpoint saved"));
}

#[cfg(unix)]
#[test]
fn signal_and_json_stdout() {
    let temp = TempDir::new().unwrap();
    assert!(lifeline()
        .current_dir(temp.path())
        .arg("init")
        .status()
        .unwrap()
        .success());
    let result = lifeline()
        .current_dir(temp.path())
        .args(["--json", "run", "sh", "-c", "echo hello; kill -TERM $$"])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(143));
    let record: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(record["status"], "failed");
}
