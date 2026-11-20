use std::path::Path;
use xtask::emulator::{ASSETS, RELEASE, asset, chosen, installed, url};

#[test]
fn each_supported_host_takes_the_asset_of_its_platform() {
    for (os, arch, suffix) in [
        ("macos", "aarch64", "aarch64-apple-darwin"),
        ("macos", "x86_64", "x86_64-apple-darwin"),
        ("linux", "aarch64", "aarch64-linux-gnu"),
        ("linux", "x86_64", "x86_64-linux-gnu"),
    ] {
        let chosen = asset(os, arch);
        assert!(
            chosen.is_some_and(|chosen| chosen.name.ends_with(&format!("{suffix}.tar.xz"))),
            "{os} {arch}: {chosen:?}"
        );
    }
    for (os, arch) in [
        ("windows", "x86_64"),
        ("macos", "riscv64"),
        ("freebsd", "x86_64"),
    ] {
        assert_eq!(asset(os, arch), None, "{os} {arch}");
    }
}

#[test]
fn every_asset_names_the_pinned_release_and_a_digest_of_sixty_four_hexadecimal_digits() {
    assert_eq!(RELEASE, "esp-develop-9.2.2-20261109");
    for chosen in &ASSETS {
        assert!(
            chosen
                .name
                .starts_with("qemu-riscv32-softmmu-esp_develop_9.2.2_20261109-"),
            "{chosen:?}"
        );
        assert_eq!(chosen.sha256.len(), 64, "{chosen:?}");
        assert!(
            chosen
                .sha256
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)),
            "{chosen:?}"
        );
    }
}

#[test]
fn an_asset_downloads_from_the_release_of_the_publisher() {
    let chosen = asset("macos", "aarch64");
    assert_eq!(
        chosen.map(url).as_deref(),
        Some(
            "https://github.com/espressif/qemu/releases/download/esp-develop-9.2.2-20261109/qemu-riscv32-softmmu-esp_develop_9.2.2_20261109-aarch64-apple-darwin.tar.xz"
        )
    );
    assert_eq!(
        chosen.map(|chosen| chosen.sha256),
        Some("18b6b9dc75463abce3a2f4c41feb93cc3c400938ced7d60e2cd7634622e250d7"),
        "the digest equals the one that the release lists"
    );
}

#[test]
fn a_named_emulator_comes_first_and_an_installed_one_before_the_search_path() {
    let copy = Path::new("target/emulator/esp-develop-9.2.2-20261109/qemu/bin/qemu-system-riscv32");
    assert_eq!(
        chosen(Some("/opt/qemu/bin/qemu-system-riscv32".into()), copy, true),
        Path::new("/opt/qemu/bin/qemu-system-riscv32")
    );
    assert_eq!(chosen(None, copy, true), copy);
    assert_eq!(
        chosen(None, copy, false),
        Path::new("qemu-system-riscv32"),
        "without a copy, the search path names the emulator"
    );
}

#[test]
fn the_installed_emulator_lives_under_a_directory_of_its_release() {
    assert_eq!(
        installed(Path::new("target/emulator")),
        Path::new("target/emulator/esp-develop-9.2.2-20261109/qemu/bin/qemu-system-riscv32")
    );
}
