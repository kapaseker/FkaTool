#![cfg(target_os = "linux")]

use fka_tool::{os::current_platform, platform};
use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf, process::Command};

#[test]
fn launcher_runs_an_executable_with_spaces_in_its_path() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("hello world");
    fs::write(&path, "#!/bin/sh\nprintf 'ok'\n").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    let output = current_platform()
        .launch(path.to_str().unwrap())
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"ok");
}

#[test]
fn git_scan_preserves_executable_bit_changes() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    let git = |args: &[&str]| {
        let output = Command::new("git")
            .current_dir(dir)
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "{:?}", output);
        output.stdout
    };
    git(&["init", "-q"]);
    git(&["config", "core.filemode", "true"]);
    let path = dir.join("build.sh");
    fs::write(&path, "#!/bin/sh\n").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    git(&["add", "build.sh"]);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    current_platform().prepare_project(dir);
    let status = platform::fetch_single_project_status_lines(dir.to_str().unwrap(), ".").unwrap();
    assert_eq!(git(&["config", "core.filemode"]), b"true\n");
    assert!(status.iter().any(|s| s.starts_with("AM ")), "{status:?}");
}

#[test]
#[ignore = "requires FKA_TEST_APK pointing to a signed APK and Android build-tools"]
fn read_signed_apk() {
    let path = PathBuf::from(std::env::var_os("FKA_TEST_APK").unwrap());
    assert!(
        !platform::read_apk_manifest(&path)
            .unwrap()
            .package
            .is_empty()
    );
    let (sha1, sha256) = platform::get_apk_signature(&path).unwrap();
    assert_eq!(sha1.replace(':', "").len(), 40);
    assert_eq!(sha256.replace(':', "").len(), 64);
}

#[test]
fn xdg_database_persists_across_processes() {
    // 子进程使用隔离的数据目录，避免修改并行测试的环境变量。
    if let Some(root) = std::env::var_os("FKA_TEST_XDG_ROOT") {
        let root = PathBuf::from(root);
        assert_eq!(
            current_platform().data_dir().unwrap(),
            root.join("data/fkatool")
        );
        assert_eq!(
            current_platform().cache_dir().unwrap(),
            root.join("cache/fkatool")
        );
        let db = fka_tool::db::Db::new().unwrap();
        if std::env::var_os("FKA_TEST_WRITE").is_some() {
            db.set_setting("linux_test", "saved").unwrap();
        } else {
            assert_eq!(
                db.get_setting("linux_test").unwrap().as_deref(),
                Some("saved")
            );
        }
        return;
    }
    let temp = tempfile::tempdir().unwrap();
    let mut process = Command::new(std::env::current_exe().unwrap());
    process
        .args(["--exact", "xdg_database_persists_across_processes"])
        .env("FKA_TEST_XDG_ROOT", temp.path())
        .env("XDG_DATA_HOME", temp.path().join("data"))
        .env("XDG_CACHE_HOME", temp.path().join("cache"));
    assert!(
        process
            .env("FKA_TEST_WRITE", "1")
            .status()
            .unwrap()
            .success()
    );
    assert!(temp.path().join("data/fkatool/data.db").is_file());
    assert!(
        process
            .env_remove("FKA_TEST_WRITE")
            .status()
            .unwrap()
            .success()
    );
}
