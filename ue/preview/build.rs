use std::{env, fs, path::PathBuf};

fn main() {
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
