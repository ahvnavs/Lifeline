use std::fs;
use std::process::Command;
use tempfile::TempDir;

fn lifeline() -> Command {
    Command::new(env!("CARGO_BIN_EXE_lifeline"))
}

#[test]
fn policy_profiles_and_validation() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path();
    assert!(lifeline()
        .current_dir(root)
        .arg("init")
        .status()
        .unwrap()
        .success());

    let profiles = lifeline()
        .current_dir(root)
        .args(["policy", "profiles", "--json"])
        .output()
        .unwrap();
    assert!(profiles.status.success());
    let list: serde_json::Value = serde_json::from_slice(&profiles.stdout).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 4);

    // Invalid profile rejected with exit 5
    let bad = lifeline()
        .current_dir(root)
        .args(["policy", "show", "--profile", "nonexistent"])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(5));

    // Invalid policy.toml trying to weaken protect_lifeline_dir on guarded rejected
    fs::write(
        root.join(".lifeline/policy.toml"),
        "schema_version = 1\nprofile = \"guarded\"\nnetwork = \"allowed\"\nproject_write = true\nprotect_lifeline_dir = false\nrequire_enforcement = true\n",
    )
    .unwrap();
    let val = lifeline()
        .current_dir(root)
        .args(["policy", "validate"])
        .output()
        .unwrap();
    assert_eq!(val.status.code(), Some(5));
}

#[cfg(unix)]
#[test]
fn enforced_profiles_fail_closed_and_write_audit_event() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path();
    assert!(lifeline()
        .current_dir(root)
        .arg("init")
        .status()
        .unwrap()
        .success());

    // Guarded, offline, and read-only must fail closed (exit 4) and NOT run the child
    for profile in ["guarded", "offline", "read-only"] {
        let sentinel = root.join(format!("should_not_exist_{profile}"));
        let out = lifeline()
            .current_dir(root)
            .args([
                "run",
                "--profile",
                profile,
                "--json",
                "sh",
                "-c",
                &format!("touch {}", sentinel.display()),
            ])
            .output()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(4),
            "expected fail-closed exit 4 for {profile}"
        );
        assert!(
            !sentinel.exists(),
            "child command must NOT execute when {profile} fails closed"
        );
    }

    // Audit log records ENFORCEMENT_FAILED with enforced = false
    let audit_out = lifeline()
        .current_dir(root)
        .args(["audit", "--json"])
        .output()
        .unwrap();
    assert!(audit_out.status.success());
    let events: serde_json::Value = serde_json::from_slice(&audit_out.stdout).unwrap();
    assert!(events
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["event"] == "ENFORCEMENT_FAILED" && e["enforced"] == false));
}
