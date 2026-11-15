use crate::{TaskError, at, digest, run};
use object::{Object, ObjectSymbol};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
use xtask::{
    firmware::{
        ComponentInputs, Selection, Variant, components_manifest, forbidden_symbol, missing_symbol,
        unmet_setting,
    },
    image::{self, Expectation},
};

const WORKSPACE: &str = "firmware";
const TARGET: &str = "riscv32imafc-esp-espidf";
const BINARY: &str = "bringup";
const IMAGES: &str = "target/firmware";
const PARTITION_TABLE: &str = "firmware/partitions.csv";
const PARTITION_TABLE_OFFSET: usize = 0x8000;
const LOWEST_REVISION: u16 = 300;
const FORBIDDEN_SYMBOLS: [&str; 2] = ["i2c_acquire_bus_handle", "esp_bt_controller_init"];
const REQUIRED_SYMBOLS: [&str; 11] = [
    "esp_extconn_init",
    "esp_wifi_init",
    "esp_wifi_scan_start",
    "esp_wifi_connect",
    "esp_bluedroid_init",
    "esp_ble_gap_start_scanning",
    "knob_usb_start",
    "usb_new_phy",
    "tud_hid_n_report",
    "cdcd_init",
    "midid_init",
];
const REQUIRED_SETTINGS: [(&str, &str); 22] = [
    ("CONFIG_IDF_TARGET", "\"esp32p4\""),
    ("CONFIG_ESP32P4_REV_MIN_FULL", "300"),
    ("CONFIG_ESPTOOLPY_FLASHSIZE", "\"32MB\""),
    ("CONFIG_SPIRAM_MODE_HEX", "y"),
    ("CONFIG_ESP_HOST_WIFI_ENABLED", "y"),
    ("CONFIG_ESP_WIFI_CONTROLLER_TARGET", "\"esp32\""),
    ("CONFIG_BT_BLUEDROID_ENABLED", "y"),
    ("CONFIG_BT_CONTROLLER_DISABLED", "y"),
    ("CONFIG_BT_GATTS_ENABLE", "y"),
    ("CONFIG_ESP_EXT_CONN_ENABLE", "y"),
    ("CONFIG_ESP_EXT_CONN_WIFI_ENABLE", "y"),
    ("CONFIG_ESP_EXT_CONN_BT_ENABLE", "y"),
    ("CONFIG_ESP_EXT_CONN_VIA_SDIO", "y"),
    ("CONFIG_ESP_EXT_CONN_SDIO_SLOT", "1"),
    ("CONFIG_ESP_EXT_CONN_SDIO_CLK_PIN", "18"),
    ("CONFIG_ESP_EXT_CONN_SDIO_CMD_PIN", "19"),
    ("CONFIG_ESP_EXT_CONN_SDIO_D0_PIN", "14"),
    ("CONFIG_ESP_EXT_CONN_SDIO_D1_PIN", "15"),
    ("CONFIG_ESP_EXT_CONN_SDIO_D2_PIN", "16"),
    ("CONFIG_ESP_EXT_CONN_SDIO_D3_PIN", "17"),
    ("CONFIG_ESP_EXT_CONN_SLAVE_ENABLE_PIN", "54"),
    ("CONFIG_ESP_EXT_CONN_SLAVE_BOOT_PIN", "6"),
];

fn toolchain() -> Result<String, TaskError> {
    let path = Path::new(WORKSPACE).join("rust-toolchain.toml");
    let text = fs::read_to_string(&path).map_err(|error| at(&path, error))?;
    text.parse::<toml::Table>()
        .map_err(|error| at(&path, error))?
        .get("toolchain")
        .and_then(|toolchain| toolchain.get("channel"))
        .and_then(toml::Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| at(&path, "toolchain.channel is absent"))
}

fn find(directory: &Path, name: &str, found: &mut Vec<PathBuf>) -> Result<(), TaskError> {
    for entry in fs::read_dir(directory).map_err(|error| at(directory, error))? {
        let entry = entry.map_err(|error| at(directory, error))?;
        let path = entry.path();
        let kind = entry.file_type().map_err(|error| at(&path, error))?;
        if kind.is_dir() {
            find(&path, name, found)?;
        } else if kind.is_file() && entry.file_name() == name {
            found.push(path);
        }
    }
    Ok(())
}

fn text(path: &Path) -> Result<&str, TaskError> {
    path.to_str().ok_or_else(|| at(path, "path is not UTF-8"))
}

fn bootloader(build: &Path) -> Result<PathBuf, TaskError> {
    let mut found = Vec::new();
    find(build, "bootloader.bin", &mut found)?;
    found.sort();
    let first = found
        .first()
        .cloned()
        .ok_or_else(|| at(build, "the framework built no bootloader"))?;
    let expected = digest(&first)?;
    for other in &found {
        if digest(other)? != expected {
            return Err(at(other, "bootloader copies differ"));
        }
    }
    Ok(first)
}

fn generated_settings(build: &Path) -> Result<String, TaskError> {
    let mut found = Vec::new();
    find(build, "sdkconfig", &mut found)?;
    found.retain(|path| {
        path.parent()
            .and_then(Path::file_name)
            .is_some_and(|parent| parent == "out")
    });
    match found.as_slice() {
        [path] => fs::read_to_string(path).map_err(|error| at(path, error)),
        _ => Err(at(
            build,
            format!("expected one generated sdkconfig, found {}", found.len()),
        )),
    }
}

fn cargo(variant: Variant, toolchain: &str, operation: &[&str]) -> Result<PathBuf, TaskError> {
    let workspace = fs::canonicalize(WORKSPACE).map_err(|error| at(Path::new(WORKSPACE), error))?;
    let target_directory = workspace.join("target").join(variant.name());
    println!(
        "phase=firmware variant={} framework={} operation={operation:?}",
        variant.name(),
        variant.framework()
    );
    let repository = workspace
        .parent()
        .ok_or_else(|| at(&workspace, "firmware workspace has no parent"))?;
    let manifest = target_directory.join("components.toml");
    fs::create_dir_all(&target_directory).map_err(|error| at(&target_directory, error))?;
    fs::write(
        &manifest,
        components_manifest(
            variant.radio(),
            &ComponentInputs {
                vendored_radio: text(&repository.join("vendor/esp-extconn"))?,
                local: text(&workspace.join("components/knob_usb"))?,
                bindings: text(&workspace.join("components/bindings.h"))?,
            },
        ),
    )
    .map_err(|error| at(&manifest, error))?;
    let (subcommand, rest) = operation
        .split_first()
        .ok_or_else(|| TaskError("firmware operation names no Cargo subcommand".to_owned()))?;
    let status = Command::new("cargo")
        .arg(format!("+{toolchain}"))
        .arg(subcommand)
        .args(["--locked", "--release"])
        .arg("--target-dir")
        .arg(&target_directory)
        .args(rest)
        .current_dir(&workspace)
        .env("RUSTUP_TOOLCHAIN", toolchain)
        .env("ESP_IDF_VERSION", variant.framework())
        .env(
            "ESP_IDF_SDKCONFIG_DEFAULTS",
            variant.sdkconfig_defaults().join(";"),
        )
        .env("ESP_IDF_SYS_EXTRA_COMPONENTS_FILE", &manifest)
        .env("CARGO_WORKSPACE_DIR", &workspace)
        .status()
        .map_err(|error| TaskError(format!("cargo: {error}")))?;
    if !status.success() {
        return Err(TaskError(format!(
            "firmware variant {} failed {subcommand}: {status}",
            variant.name()
        )));
    }
    Ok(target_directory)
}

fn one(variant: Variant, toolchain: &str) -> Result<(), TaskError> {
    let target_directory = cargo(variant, toolchain, &["build", "--bin", BINARY])?;
    let release = target_directory.join(TARGET).join("release");
    let build = release.join("build");
    let executable = release.join(BINARY);
    let output = Path::new(IMAGES).join(format!("{}.bin", variant.name()));
    fs::create_dir_all(IMAGES).map_err(|error| at(Path::new(IMAGES), error))?;
    run(
        "espflash",
        &[
            "save-image",
            "--chip",
            "esp32p4",
            "--merge",
            "--flash-size",
            "32mb",
            "--flash-mode",
            "dio",
            "--flash-freq",
            "80mhz",
            "--min-chip-rev",
            &format!("{}.{}", LOWEST_REVISION / 100, LOWEST_REVISION % 100),
            "--bootloader",
            text(&bootloader(&build)?)?,
            "--partition-table",
            PARTITION_TABLE,
            "--skip-update-check",
            text(&executable)?,
            text(&output)?,
        ],
    )?;
    let bytes = fs::read(&output).map_err(|error| at(&output, error))?;
    image::check(
        &bytes,
        &Expectation {
            partition_table_offset: PARTITION_TABLE_OFFSET,
            lowest_revision: LOWEST_REVISION,
            framework: variant.framework(),
        },
    )
    .map_err(|fault| at(&output, fault))?;
    if let Some((key, value)) = unmet_setting(&generated_settings(&build)?, &REQUIRED_SETTINGS) {
        return Err(at(
            &build,
            format!("generated sdkconfig lacks {key}={value}"),
        ));
    }
    let program = fs::read(&executable).map_err(|error| at(&executable, error))?;
    let object = object::File::parse(program.as_slice()).map_err(|error| at(&executable, error))?;
    let symbols: Vec<&str> = object
        .symbols()
        .filter_map(|symbol| symbol.name().ok())
        .collect();
    if let Some(symbol) = missing_symbol(&symbols, &REQUIRED_SYMBOLS) {
        return Err(at(
            &executable,
            format!("program doesn't link the required symbol {symbol}"),
        ));
    }
    if let Some(symbol) = forbidden_symbol(symbols.iter().copied(), &FORBIDDEN_SYMBOLS) {
        return Err(at(
            &executable,
            format!("program links the forbidden symbol {symbol}"),
        ));
    }
    println!(
        "phase=firmware variant={} image={} verdict=passed",
        variant.name(),
        output.display()
    );
    Ok(())
}

pub fn build(selection: Selection) -> Result<(), TaskError> {
    let toolchain = toolchain()?;
    for variant in selection.variants() {
        one(*variant, &toolchain)?;
    }
    Ok(())
}

pub fn lint(selection: Selection) -> Result<(), TaskError> {
    let toolchain = toolchain()?;
    for variant in selection.variants() {
        cargo(
            *variant,
            &toolchain,
            &["clippy", "--lib", "--bins", "--", "-D", "warnings"],
        )?;
    }
    Ok(())
}
