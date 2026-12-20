use std::fs;
use std::path::PathBuf;
use std::process::Command;
use tempfile::TempDir;

fn lifeline() -> Command {
    Command::new(env!("CARGO_BIN_EXE_lifeline"))
}

#[test]
fn fork_compare_three_way_accept_and_discard() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path();
    fs::write(root.join("shared.txt"), "base\n").unwrap();
    fs::write(root.join("orig_only.txt"), "base\n").unwrap();
    assert!(lifeline()
        .current_dir(root)
        .arg("init")
        .status()
        .unwrap()
        .success());

    // Invalid workspace name rejected
    let bad = lifeline()
        .current_dir(root)
        .args(["fork", "../escape"])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(2));

    // Create two experiments from same baseline
    let f_a = lifeline()
        .current_dir(root)
        .args(["fork", "exp-a", "--json"])
        .output()
        .unwrap();
    assert!(f_a.status.success());
    let ws_a: serde_json::Value = serde_json::from_slice(&f_a.stdout).unwrap();
    let ws_a_path = PathBuf::from(ws_a["path"].as_str().unwrap());
    let base_id = ws_a["baseline_checkpoint"].as_str().unwrap().to_string();

    let f_b = lifeline()
        .current_dir(root)
        .args(["fork", "exp-b", "--from", &base_id, "--json"])
        .output()
        .unwrap();
    assert!(f_b.status.success());
    let ws_b: serde_json::Value = serde_json::from_slice(&f_b.stdout).unwrap();
    let ws_b_path = PathBuf::from(ws_b["path"].as_str().unwrap());

    // Modify exp-a (inode must be independent from original)
    fs::write(ws_a_path.join("shared.txt"), "from exp-a\n").unwrap();
    fs::write(ws_a_path.join("new_from_a.txt"), "added in a\n").unwrap();
    assert_eq!(
        fs::read_to_string(root.join("shared.txt")).unwrap(),
        "base\n"
    );

    // Modify original-only file in original project
    fs::write(root.join("orig_only.txt"), "original edit\n").unwrap();

    // Compare
    let cmp_out = lifeline()
        .current_dir(root)
        .args(["compare", "--json"])
        .output()
        .unwrap();
    assert!(cmp_out.status.success());
    let comps: serde_json::Value = serde_json::from_slice(&cmp_out.stdout).unwrap();
    assert_eq!(comps.as_array().unwrap().len(), 2);

    // Dry-run accept exp-a preserves original-only edit and does not mutate original
    let dry_out = lifeline()
        .current_dir(root)
        .args(["accept", "exp-a", "--dry-run", "--json"])
        .output()
        .unwrap();
    assert!(dry_out.status.success());
    let plan: serde_json::Value = serde_json::from_slice(&dry_out.stdout).unwrap();
    assert_eq!(plan["create_count"], 1);
    assert_eq!(plan["replace_count"], 1);
    assert_eq!(plan["preserve_original_count"], 1);
    assert_eq!(plan["conflict_count"], 0);
    assert_eq!(
        fs::read_to_string(root.join("shared.txt")).unwrap(),
        "base\n"
    );

    // Apply accept exp-a
    let acc_out = lifeline()
        .current_dir(root)
        .args(["accept", "exp-a", "--json"])
        .output()
        .unwrap();
    assert!(acc_out.status.success());
    assert_eq!(
        fs::read_to_string(root.join("shared.txt")).unwrap(),
        "from exp-a\n"
    );
    assert_eq!(
        fs::read_to_string(root.join("new_from_a.txt")).unwrap(),
        "added in a\n"
    );
    // Original-only change preserved!
    assert_eq!(
        fs::read_to_string(root.join("orig_only.txt")).unwrap(),
        "original edit\n"
    );

    // Conflict detection: exp-b also edited shared.txt differently
    fs::write(ws_b_path.join("shared.txt"), "from exp-b\n").unwrap();
    let conflict_out = lifeline()
        .current_dir(root)
        .args(["accept", "exp-b", "--json"])
        .output()
        .unwrap();
    assert_eq!(conflict_out.status.code(), Some(8)); // IntegrityError (paused on conflict)
                                                     // Original must remain untouched!
    assert_eq!(
        fs::read_to_string(root.join("shared.txt")).unwrap(),
        "from exp-a\n"
    );

    // Discard dry-run keeps exp-b; real discard removes exp-b dir and keeps baseline checkpoint
    assert!(lifeline()
        .current_dir(root)
        .args(["discard", "exp-b", "--dry-run"])
        .status()
        .unwrap()
        .success());
    assert!(ws_b_path.exists());

    assert!(lifeline()
        .current_dir(root)
        .args(["discard", "exp-b"])
        .status()
        .unwrap()
        .success());
    assert!(!ws_b_path.exists());
    assert!(lifeline()
        .current_dir(root)
        .args(["verify", &base_id])
        .status()
        .unwrap()
        .success());
}
