//! packaging/linux/install.sh is the Omarchy / Asahi install path for the aarch64 tarball
//! (ci/package-linux-aarch64.sh, dot-4uzgol.124): binary to ~/.local/bin, desktop entry and hicolor
//! icons under ~/.local/share, `--uninstall` removes them. Runs against a fake unpacked tarball.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const NAME: &str = "oats-meetings-rs";

fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)
}

/// The tarball layout: bin/, share/applications, share/icons/hicolor and install.sh at the top.
fn fake_tarball(dir: &Path) -> PathBuf {
    let root = dir.join(format!("{NAME}-0.0.0-linux-aarch64"));
    std::fs::create_dir_all(root.join("bin")).unwrap();
    std::fs::write(root.join("bin").join(NAME), "#!/bin/sh\necho fake\n").unwrap();
    let apps = root.join("share/applications");
    std::fs::create_dir_all(&apps).unwrap();
    std::fs::copy(
        repo("packaging/linux/oats-meetings-rs.desktop"),
        apps.join(format!("{NAME}.desktop")),
    )
    .unwrap();
    for size in ["48x48", "256x256"] {
        let d = root.join(format!("share/icons/hicolor/{size}/apps"));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(format!("{NAME}.png")), "png").unwrap();
    }
    std::fs::copy(repo("packaging/linux/install.sh"), root.join("install.sh")).unwrap();
    // The bin bit survives `tar`; set it here as the tarball would carry it.
    Command::new("chmod")
        .args(["755"])
        .arg(root.join("bin").join(NAME))
        .status()
        .unwrap();
    root
}

fn install(root: &Path, home: &Path, args: &[&str]) -> Output {
    Command::new("bash")
        .arg(root.join("install.sh"))
        .args(args)
        .env("HOME", home)
        .env_remove("PREFIX")
        .output()
        .expect("bash runs")
}

fn ok(o: &Output) {
    assert!(
        o.status.success(),
        "install.sh failed: {}\n{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
}

#[test]
fn installs_into_local_bin_with_an_absolute_exec_and_uninstalls() {
    let tmp = tempfile::tempdir().unwrap();
    let root = fake_tarball(tmp.path());
    let home = tmp.path().join("home");
    std::fs::create_dir_all(&home).unwrap();

    ok(&install(&root, &home, &[]));
    let bin = home.join(".local/bin").join(NAME);
    let out = Command::new(&bin).output().expect("installed binary runs");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "fake\n");
    let desktop = home
        .join(".local/share/applications")
        .join(format!("{NAME}.desktop"));
    let entry = std::fs::read_to_string(&desktop).unwrap();
    assert!(
        entry
            .lines()
            .any(|l| l == format!("Exec={}", bin.display())),
        "Exec is the installed binary's absolute path:\n{entry}"
    );
    assert!(
        entry.lines().any(|l| l == format!("Icon={NAME}")),
        "{entry}"
    );
    let icon = |size: &str| home.join(format!(".local/share/icons/hicolor/{size}/apps/{NAME}.png"));
    assert!(icon("48x48").is_file() && icon("256x256").is_file());

    ok(&install(&root, &home, &["--uninstall"]));
    assert!(!bin.exists() && !desktop.exists());
    assert!(!icon("48x48").exists() && !icon("256x256").exists());
}

#[test]
fn prefix_overrides_local_and_a_bad_flag_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let root = fake_tarball(tmp.path());
    let prefix = tmp.path().join("opt");
    let o = Command::new("bash")
        .arg(root.join("install.sh"))
        .env("HOME", tmp.path().join("nohome"))
        .env("PREFIX", &prefix)
        .output()
        .unwrap();
    ok(&o);
    assert!(prefix.join("bin").join(NAME).is_file());
    assert!(!tmp.path().join("nohome/.local").exists());

    let bad = install(&root, tmp.path(), &["--frobnicate"]);
    assert_eq!(bad.status.code(), Some(2));
}

#[test]
fn refuses_to_run_outside_an_unpacked_tarball() {
    let tmp = tempfile::tempdir().unwrap();
    let lone = tmp.path().join("lone");
    std::fs::create_dir_all(&lone).unwrap();
    std::fs::copy(repo("packaging/linux/install.sh"), lone.join("install.sh")).unwrap();
    let o = install(&lone, &tmp.path().join("home"), &[]);
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("missing"));
}
