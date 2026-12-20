use std::fs;
use std::path::Path;
use std::process::Command;
use tempfile::TempDir;

fn lifeline_bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_lifeline"))
}

#[test]
fn cli_help_and_version_succeed() {
    let help = lifeline_bin().arg("--help").output().expect("run --help");
    assert!(help.status.success());
    let stdout = String::from_utf8_lossy(&help.stdout);
    assert!(stdout.contains("doctor"));
    assert!(stdout.contains("init"));
    assert!(stdout.contains("status"));

    let ver = lifeline_bin()
        .arg("--version")
        .output()
        .expect("run --version");
    assert!(ver.status.success());
    assert!(String::from_utf8_lossy(&ver.stdout).contains(env!("CARGO_PKG_VERSION")));
}

#[test]
fn unknown_command_and_invalid_args_fail_with_exit_2() {
    let out = lifeline_bin()
        .arg("nonexistent-command")
        .output()
        .expect("run unknown command");
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn doctor_human_and_json_output() {
    let human = lifeline_bin()
        .env("NO_COLOR", "1")
        .arg("doctor")
        .output()
        .expect("run doctor");
    assert!(human.status.success());
    let stdout = String::from_utf8_lossy(&human.stdout);
    assert!(stdout.contains("Lifeline Doctor"));
    assert!(stdout.contains("enforced=false"));

    let json_out = lifeline_bin()
        .args(["doctor", "--json"])
        .output()
        .expect("run doctor --json");
    assert!(json_out.status.success());
    let parsed: serde_json::Value =
        serde_json::from_slice(&json_out.stdout).expect("valid doctor json");
    assert_eq!(parsed["version"], env!("CARGO_PKG_VERSION"));
    assert!(parsed["isolation"].is_array());
    assert!(parsed["agents"].is_array());
}

#[test]
fn init_is_idempotent_and_preserves_existing_config() {
    let dir = TempDir::new().expect("tempdir");

    // Status before init
    let before = lifeline_bin()
        .current_dir(dir.path())
        .args(["status", "--json"])
        .output()
        .expect("status before init");
    assert!(before.status.success());
    let before_json: serde_json::Value = serde_json::from_slice(&before.stdout).unwrap();
    assert_eq!(before_json["initialized"], false);

    // First init
    let init1 = lifeline_bin()
        .current_dir(dir.path())
        .args(["init", "--json"])
        .output()
        .expect("init1");
    assert!(init1.status.success());
    let init1_json: serde_json::Value = serde_json::from_slice(&init1.stdout).unwrap();
    assert_eq!(init1_json["already_initialized"], false);

    // Customize config slightly (valid schema_version = 1)
    let cfg_path = dir.path().join(".lifeline/config.toml");
    let custom_cfg = "schema_version = 1\n\n[exclusions]\npatterns = [\".lifeline/\", \"custom/\"]\n\n[storage]\nmax_file_size_bytes = 1024\n";
    fs::write(&cfg_path, custom_cfg).unwrap();

    // Second init preserves config
    let init2 = lifeline_bin()
        .current_dir(dir.path())
        .args(["init", "--json"])
        .output()
        .expect("init2");
    assert!(init2.status.success());
    let init2_json: serde_json::Value = serde_json::from_slice(&init2.stdout).unwrap();
    assert_eq!(init2_json["already_initialized"], true);
    assert_eq!(fs::read_to_string(&cfg_path).unwrap(), custom_cfg);

    // Status after init
    let after = lifeline_bin()
        .current_dir(dir.path())
        .args(["status", "--json"])
        .output()
        .expect("status after init");
    assert!(after.status.success());
    let after_json: serde_json::Value = serde_json::from_slice(&after.stdout).unwrap();
    assert_eq!(after_json["initialized"], true);
    assert_eq!(after_json["storage_ready"], true);
    assert_eq!(after_json["exclusion_count"], 2);
}

#[test]
fn invalid_config_and_unsupported_schema_return_exit_5() {
    let dir = TempDir::new().expect("tempdir");
    assert!(lifeline_bin()
        .current_dir(dir.path())
        .arg("init")
        .output()
        .unwrap()
        .status
        .success());

    let cfg_path = dir.path().join(".lifeline/config.toml");
    fs::write(&cfg_path, "this is not valid toml = [[[").unwrap();
    let bad = lifeline_bin()
        .current_dir(dir.path())
        .args(["status", "--json"])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(5));
    let err_json: serde_json::Value = serde_json::from_slice(&bad.stdout).unwrap();
    assert_eq!(err_json["error"]["category"], "config_error");

    fs::write(&cfg_path, "schema_version = 999\n").unwrap();
    let unsupported = lifeline_bin()
        .current_dir(dir.path())
        .args(["status", "--json"])
        .output()
        .unwrap();
    assert_eq!(unsupported.status.code(), Some(5));
}

#[test]
fn paths_with_spaces_unicode_and_nested_discovery() {
    let base = TempDir::new().expect("tempdir");
    let project = base.path().join("my project αβγ");
    let nested = project.join("sub dir").join("deep");
    fs::create_dir_all(&nested).unwrap();

    assert!(lifeline_bin()
        .current_dir(&project)
        .arg("init")
        .output()
        .unwrap()
        .status
        .success());

    let status = lifeline_bin()
        .current_dir(&nested)
        .args(["status", "--json"])
        .output()
        .unwrap();
    assert!(status.status.success());
    let json: serde_json::Value = serde_json::from_slice(&status.stdout).unwrap();
    assert_eq!(json["initialized"], true);
    assert_eq!(
        fs::canonicalize(Path::new(json["project_root"].as_str().unwrap())).unwrap(),
        fs::canonicalize(project.as_path()).unwrap()
    );
}

#[test]
fn existing_git_working_tree_is_preserved() {
    let dir = TempDir::new().expect("tempdir");
    assert!(Command::new("git")
        .current_dir(dir.path())
        .args(["init", "-q"])
        .status()
        .unwrap()
        .success());

    fs::write(dir.path().join("staged.txt"), "staged\n").unwrap();
    assert!(Command::new("git")
        .current_dir(dir.path())
        .args(["add", "staged.txt"])
        .status()
        .unwrap()
        .success());
    fs::write(dir.path().join("unstaged.txt"), "unstaged\n").unwrap();

    assert!(lifeline_bin()
        .current_dir(dir.path())
        .arg("init")
        .output()
        .unwrap()
        .status
        .success());
    assert!(lifeline_bin()
        .current_dir(dir.path())
        .arg("status")
        .output()
        .unwrap()
        .status
        .success());

    assert_eq!(
        fs::read_to_string(dir.path().join("staged.txt")).unwrap(),
        "staged\n"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("unstaged.txt")).unwrap(),
        "unstaged\n"
    );
}

#[cfg(unix)]
#[test]
fn f01_rejects_symlinked_lifeline_dir_and_preserves_target() {
    use std::os::unix::fs::{symlink, PermissionsExt};

    let base = TempDir::new().expect("tempdir");
    let ext = base.path().join("external");
    fs::create_dir(&ext).unwrap();
    fs::set_permissions(&ext, fs::Permissions::from_mode(0o755)).unwrap();

    let proj = base.path().join("proj");
    fs::create_dir(&proj).unwrap();
    symlink(&ext, proj.join(".lifeline")).unwrap();

    let init = lifeline_bin()
        .current_dir(&proj)
        .args(["init", "--json"])
        .output()
        .unwrap();
    assert_eq!(init.status.code(), Some(8)); // IntegrityError

    let status = lifeline_bin()
        .current_dir(&proj)
        .args(["status", "--json"])
        .output()
        .unwrap();
    assert_eq!(status.status.code(), Some(8));

    // External target directory must remain completely untouched.
    assert!(fs::read_dir(&ext).unwrap().next().is_none());
    let mode = fs::metadata(&ext).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o755);
}

#[cfg(unix)]
#[test]
fn f01_rejects_dangling_and_file_symlinks() {
    use std::os::unix::fs::symlink;

    let base = TempDir::new().expect("tempdir");

    // S02: dangling .lifeline symlink
    let p_dangling = base.path().join("dangling");
    fs::create_dir(&p_dangling).unwrap();
    symlink(
        base.path().join("nonexistent"),
        p_dangling.join(".lifeline"),
    )
    .unwrap();
    assert_eq!(
        lifeline_bin()
            .current_dir(&p_dangling)
            .arg("init")
            .output()
            .unwrap()
            .status
            .code(),
        Some(8)
    );

    // S03/S05/S07: symlinked config.toml, state.json, store
    for entry in ["config.toml", "state.json", "store"] {
        let proj = base.path().join(format!("sym_{entry}"));
        let ext_target = base.path().join(format!("ext_{entry}"));
        fs::create_dir_all(proj.join(".lifeline")).unwrap();
        if entry == "store" {
            fs::create_dir(&ext_target).unwrap();
        } else {
            fs::write(&ext_target, "external-original\n").unwrap();
        }
        symlink(&ext_target, proj.join(".lifeline").join(entry)).unwrap();

        let init = lifeline_bin()
            .current_dir(&proj)
            .arg("init")
            .output()
            .unwrap();
        assert_eq!(
            init.status.code(),
            Some(8),
            "expected IntegrityError for symlinked {entry}"
        );
        if entry != "store" {
            assert_eq!(
                fs::read_to_string(&ext_target).unwrap(),
                "external-original\n"
            );
        }
    }
}

#[test]
fn unknown_temp_files_are_preserved_and_config_limits_enforced() {
    let dir = TempDir::new().expect("tempdir");
    assert!(lifeline_bin()
        .current_dir(dir.path())
        .arg("init")
        .output()
        .unwrap()
        .status
        .success());

    // M12: unknown temp file preserved
    let unknown_tmp = dir.path().join(".lifeline/.user_custom.tmp");
    fs::write(&unknown_tmp, "keep me\n").unwrap();
    assert!(lifeline_bin()
        .current_dir(dir.path())
        .arg("init")
        .output()
        .unwrap()
        .status
        .success());
    assert_eq!(fs::read_to_string(&unknown_tmp).unwrap(), "keep me\n");

    // Empty exclusion pattern rejected
    let cfg_path = dir.path().join(".lifeline/config.toml");
    fs::write(
        &cfg_path,
        "schema_version = 1\n[exclusions]\npatterns = [\"\"]\n[storage]\nmax_file_size_bytes = 100\n",
    )
    .unwrap();
    assert_eq!(
        lifeline_bin()
            .current_dir(dir.path())
            .args(["status", "--json"])
            .output()
            .unwrap()
            .status
            .code(),
        Some(5)
    );
}
