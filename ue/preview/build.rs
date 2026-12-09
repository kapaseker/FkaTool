use std::{env, fs, path::PathBuf};

fn main() {
    // 与主 crate 一致：从根 Cargo.toml 的 [package.metadata.wix] name 注入 FKA_APP_NAME，
    // 供共用模块 src/resource/text/shell.rs 的 env! 使用。
    let manifest = fs::read_to_string("../../Cargo.toml").unwrap();
    let mut in_wix = false;
    let mut app_name = None;
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_wix = line == "[package.metadata.wix]";
        } else if in_wix && line.split('=').next().map(str::trim) == Some("name") {
            app_name = Some(line.split_once('=').unwrap().1.trim().trim_matches('"').to_owned());
            break;
        }
    }
    println!("cargo:rustc-env=FKA_APP_NAME={}", app_name.expect("根 Cargo.toml 缺少 wix name"));
    println!("cargo:rerun-if-changed=../../Cargo.toml");

    let assets = PathBuf::from("../../assets/image");
    println!("cargo:rerun-if-changed={}", assets.display());
    let mut source = String::new();
    for folder in [assets.clone(), assets.join("app")] {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                continue;
            }
            let name = path.strip_prefix(&assets).unwrap().with_extension("");
            let name = name
                .to_str()
                .unwrap()
                .replace(['\\', '/', '-'], "_")
                .to_uppercase();
            let path = path.canonicalize().unwrap();
            source.push_str(&format!(
                "pub const {name}: &[u8] = include_bytes!({path:?});\n"
            ));
        }
    }
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("generated_images.rs"),
        source,
    )
    .unwrap();
}
