use std::fs;
use std::process::Command;
use tempfile::TempDir;

fn lifeline() -> Command {
    Command::new(env!("CARGO_BIN_EXE_lifeline"))
}

#[test]
fn full_checkpoint_diff_restore_and_undo_workflow() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path();

    // Init git repo with staged + unstaged + untracked changes
    assert!(Command::new("git")
        .current_dir(root)
        .args(["init", "-q"])
        .status()
        .unwrap()
        .success());
    fs::write(root.join("app.txt"), "v1 working\n").unwrap();
    fs::write(root.join("empty.txt"), "").unwrap();
    fs::write(root.join("bin.dat"), [0u8, 1, 2, 255, 128]).unwrap();
    fs::create_dir_all(root.join("sub dir")).unwrap();
    fs::write(root.join("sub dir/αβγ.txt"), "unicode\n").unwrap();
    fs::write(root.join(".env"), "SECRET=do-not-capture\n").unwrap();
    assert!(Command::new("git")
        .current_dir(root)
        .args(["add", "app.txt"])
        .status()
        .unwrap()
        .success());

    // Init Lifeline and create cp1
    assert!(lifeline()
        .current_dir(root)
        .arg("init")
        .status()
        .unwrap()
        .success());
    let cp1_out = lifeline()
        .current_dir(root)
        .args(["checkpoint", "Working application", "--json"])
        .output()
        .unwrap();
    assert!(cp1_out.status.success());
    let cp1: serde_json::Value = serde_json::from_slice(&cp1_out.stdout).unwrap();
    let cp1_id = cp1["id"].as_str().unwrap().to_string();

    // `.env` must be excluded
    let captured_paths: Vec<&str> = cp1["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap())
        .collect();
    assert!(captured_paths.contains(&"app.txt"));
    assert!(captured_paths.contains(&"empty.txt"));
    assert!(captured_paths.contains(&"bin.dat"));
    assert!(captured_paths.contains(&"sub dir/αβγ.txt"));
    assert!(!captured_paths.contains(&".env"));

    // Verify cp1
    assert!(lifeline()
        .current_dir(root)
        .args(["verify", &cp1_id])
        .status()
        .unwrap()
        .success());

    // Simulate agent making edits, deleting a file, and creating a new file
    fs::write(root.join("app.txt"), "v2 broken\n").unwrap();
    fs::remove_file(root.join("empty.txt")).unwrap();
    fs::write(root.join("new_file.txt"), "keep me\n").unwrap();

    // Diff working tree against cp1
    let diff_out = lifeline()
        .current_dir(root)
        .args(["diff", &cp1_id, "--json"])
        .output()
        .unwrap();
    assert!(diff_out.status.success());
    let diff: serde_json::Value = serde_json::from_slice(&diff_out.stdout).unwrap();
    let entries = diff["entries"].as_array().unwrap();
    assert!(entries
        .iter()
        .any(|e| e["path"] == "app.txt" && e["kind"] == "modified"));
    assert!(entries
        .iter()
        .any(|e| e["path"] == "empty.txt" && e["kind"] == "deleted"));
    assert!(entries
        .iter()
        .any(|e| e["path"] == "new_file.txt" && e["kind"] == "added"));

    // Dry run must NOT modify files
    let dry = lifeline()
        .current_dir(root)
        .args(["restore", &cp1_id, "--dry-run", "--json"])
        .output()
        .unwrap();
    assert!(dry.status.success());
    assert_eq!(
        fs::read_to_string(root.join("app.txt")).unwrap(),
        "v2 broken\n"
    );

    // Restore cp1
    let res = lifeline()
        .current_dir(root)
        .args(["restore", &cp1_id, "--json"])
        .output()
        .unwrap();
    assert!(res.status.success());
    assert_eq!(
        fs::read_to_string(root.join("app.txt")).unwrap(),
        "v1 working\n"
    );
    assert_eq!(fs::read_to_string(root.join("empty.txt")).unwrap(), "");
    // New file preserved by default
    assert_eq!(
        fs::read_to_string(root.join("new_file.txt")).unwrap(),
        "keep me\n"
    );
    // Excluded `.env` preserved
    assert_eq!(
        fs::read_to_string(root.join(".env")).unwrap(),
        "SECRET=do-not-capture\n"
    );

    // Undo restores the pre-restoration v2 state
    let undo = lifeline()
        .current_dir(root)
        .args(["undo", "--json"])
        .output()
        .unwrap();
    assert!(undo.status.success());
    assert_eq!(
        fs::read_to_string(root.join("app.txt")).unwrap(),
        "v2 broken\n"
    );
}

#[test]
fn deduplication_and_corrupted_blob_detection() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path();
    fs::write(root.join("a.txt"), "same content\n").unwrap();
    fs::write(root.join("b.txt"), "same content\n").unwrap();

    assert!(lifeline()
        .current_dir(root)
        .arg("init")
        .status()
        .unwrap()
        .success());
    let cp_out = lifeline()
        .current_dir(root)
        .args(["checkpoint", "Dedup test", "--json"])
        .output()
        .unwrap();
    assert!(cp_out.status.success());
    let cp: serde_json::Value = serde_json::from_slice(&cp_out.stdout).unwrap();
    assert_eq!(cp["deduplicated_files"], 1);
    let cp_id = cp["id"].as_str().unwrap();
    let digest = cp["files"][0]["digest"].as_str().unwrap();

    // Corrupt blob and verify fails with IntegrityError (exit 8)
    let blob_path = root
        .join(".lifeline/store/blobs")
        .join(&digest[..2])
        .join(digest);
    fs::write(&blob_path, "CORRUPTED").unwrap();
    let verify = lifeline()
        .current_dir(root)
        .args(["verify", cp_id])
        .output()
        .unwrap();
    assert_eq!(verify.status.code(), Some(8));
}

#[test]
fn history_empty_state_and_undo_without_restore() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path();
    assert!(lifeline()
        .current_dir(root)
        .arg("init")
        .status()
        .unwrap()
        .success());

    let hist = lifeline()
        .current_dir(root)
        .arg("history")
        .output()
        .unwrap();
    assert!(hist.status.success());
    assert!(String::from_utf8_lossy(&hist.stdout).contains("No checkpoints yet"));

    let undo = lifeline().current_dir(root).arg("undo").output().unwrap();
    assert_eq!(undo.status.code(), Some(2));
}

#[cfg(unix)]
#[test]
fn restore_does_not_mutate_hardlinked_external_file() {
    let dir = TempDir::new().expect("tempdir");
    let ext = dir.path().join("external.txt");
    fs::write(&ext, "external-original\n").unwrap();

    let proj = dir.path().join("proj");
    fs::create_dir(&proj).unwrap();
    fs::write(proj.join("a.txt"), "v1\n").unwrap();
    assert!(lifeline()
        .current_dir(&proj)
        .arg("init")
        .status()
        .unwrap()
        .success());
    let cp_out = lifeline()
        .current_dir(&proj)
        .args(["checkpoint", "v1", "--json"])
        .output()
        .unwrap();
    let cp_id = serde_json::from_slice::<serde_json::Value>(&cp_out.stdout).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    fs::remove_file(proj.join("a.txt")).unwrap();
    fs::hard_link(&ext, proj.join("a.txt")).unwrap();

    let res = lifeline()
        .current_dir(&proj)
        .args(["restore", &cp_id, "--json"])
        .output()
        .unwrap();
    assert!(res.status.success());
    // Project file is restored to v1 via a new inode
    assert_eq!(fs::read_to_string(proj.join("a.txt")).unwrap(), "v1\n");
    // External hard-linked file MUST remain untouched!
    assert_eq!(fs::read_to_string(&ext).unwrap(), "external-original\n");
}

#[cfg(unix)]
#[test]
fn restore_rejects_symlink_parent_directory() {
    use std::os::unix::fs::symlink;

    let dir = TempDir::new().expect("tempdir");
    let ext = dir.path().join("ext_dir");
    fs::create_dir(&ext).unwrap();

    let proj = dir.path().join("proj");
    fs::create_dir_all(proj.join("sub")).unwrap();
    fs::write(proj.join("sub/file.txt"), "original\n").unwrap();
    assert!(lifeline()
        .current_dir(&proj)
        .arg("init")
        .status()
        .unwrap()
        .success());
    let cp_out = lifeline()
        .current_dir(&proj)
        .args(["checkpoint", "v1", "--json"])
        .output()
        .unwrap();
    let cp_id = serde_json::from_slice::<serde_json::Value>(&cp_out.stdout).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    fs::remove_dir_all(proj.join("sub")).unwrap();
    symlink(&ext, proj.join("sub")).unwrap();

    let res = lifeline()
        .current_dir(&proj)
        .args(["restore", &cp_id, "--json"])
        .output()
        .unwrap();
    assert_eq!(res.status.code(), Some(8)); // IntegrityError
    assert!(fs::read_dir(&ext).unwrap().next().is_none());
}

#[test]
fn undo_removes_unmodified_recreated_file_and_preserves_modified() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path();
    fs::write(root.join("gone.txt"), "will be deleted\n").unwrap();
    fs::write(root.join("edited.txt"), "will be edited\n").unwrap();
    assert!(lifeline()
        .current_dir(root)
        .arg("init")
        .status()
        .unwrap()
        .success());
    let cp_out = lifeline()
        .current_dir(root)
        .args(["checkpoint", "v1", "--json"])
        .output()
        .unwrap();
    let cp_id = serde_json::from_slice::<serde_json::Value>(&cp_out.stdout).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    fs::remove_file(root.join("gone.txt")).unwrap();
    fs::remove_file(root.join("edited.txt")).unwrap();

    // Restore recreates both files
    let res = lifeline()
        .current_dir(root)
        .args(["restore", &cp_id, "--json"])
        .output()
        .unwrap();
    assert!(res.status.success());
    assert!(root.join("gone.txt").exists());
    assert!(root.join("edited.txt").exists());

    // User modifies edited.txt after restore
    fs::write(root.join("edited.txt"), "user newer work\n").unwrap();

    // Undo removes gone.txt (unmodified) but preserves edited.txt (modified by user)
    let undo = lifeline()
        .current_dir(root)
        .args(["undo", "--json"])
        .output()
        .unwrap();
    assert!(undo.status.success());
    assert!(!root.join("gone.txt").exists());
    assert_eq!(
        fs::read_to_string(root.join("edited.txt")).unwrap(),
        "user newer work\n"
    );
}
