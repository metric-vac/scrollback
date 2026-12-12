//! Compiles the app to WebAssembly and packs the whole site into the binary,
//! so `cargo run` is the only step and there's one file to deploy.

use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

const WASM: &str = "wasm32-unknown-unknown";

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf();
    for watched in ["app/src", "app/assets", "app/build.rs", "app/Cargo.toml", "web", "Cargo.toml", "Cargo.lock"] {
        println!("cargo::rerun-if-changed={}", root.join(watched).display());
    }
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());

    // A target folder of its own: the outer cargo holds the lock on the usual one.
    let target = out.join("wasm");
    let status = Command::new(std::env::var_os("CARGO").unwrap())
        .args(["build", "-p", "app", "--profile", "web", "--target", WASM, "--target-dir"])
        .arg(&target)
        .current_dir(&root)
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env_remove("RUSTFLAGS")
        .status()
        .expect("run cargo");
    if !status.success() {
        println!("cargo::error=The WebAssembly build failed. If the target is missing, run: rustup target add {WASM}");
        std::process::exit(1);
    }

    let mut files: Vec<(String, PathBuf)> = vec![("app.wasm".into(), target.join(WASM).join("web/app.wasm"))];
    for f in std::fs::read_dir(root.join("web")).unwrap().flatten() {
        files.push((f.file_name().into_string().unwrap(), f.path()));
    }
    for p in ["tiktok", "instagram", "youtube"] {
        files.push((format!("{p}-big.ttf"), root.join(format!("app/assets/{p}-big.ttf"))));
    }
    files.sort();

    // Each build's scripts and wasm get their own addresses, so a phone that
    // kept an older copy can't run it, or mix it with newer files.
    let version = ["app.wasm", "site.js", "gl.js", "site.css"]
        .iter()
        .filter_map(|n| files.iter().find(|f| f.0 == *n))
        .flat_map(|f| std::fs::read(&f.1).unwrap())
        .fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    let v = format!("{:08x}", version as u32);
    let pins: [(&str, &[(&str, String)]); 2] = [
        ("index.html", &[("src=\"gl.js\"", format!("src=\"gl.js?v={v}\"")), ("src=\"site.js\"", format!("src=\"site.js?v={v}\"")), ("href=\"site.css\"", format!("href=\"site.css?v={v}\""))]),
        ("site.js", &[("load(\"app.wasm\")", format!("load(\"app.wasm?v={v}\")"))]),
    ];
    for (name, swaps) in pins {
        let f = files.iter_mut().find(|f| f.0 == name).unwrap();
        let mut text = std::fs::read_to_string(&f.1).unwrap();
        for (from, to) in swaps {
            assert!(text.contains(from), "{name} no longer has {from}");
            text = text.replace(from, to);
        }
        let pinned = out.join(name);
        std::fs::write(&pinned, text).unwrap();
        f.1 = pinned;
    }

    let mut list = String::from("&[\n");
    for (name, path) in files {
        let raw = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let mut packed = Vec::new();
        let params = brotli::enc::BrotliEncoderParams { quality: 9, ..Default::default() };
        brotli::BrotliCompress(&mut raw.as_slice(), &mut packed, &params).unwrap();
        let br = out.join(format!("{name}.br"));
        std::fs::write(&br, packed).unwrap();
        // FNV-1a, for the ETag.
        let hash = raw.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3));
        writeln!(list, "    Asset {{ name: {name:?}, tag: \"\\\"{hash:016x}\\\"\", raw: include_bytes!({path:?}), br: include_bytes!({br:?}) }},").unwrap();
    }
    list.push(']');
    std::fs::write(out.join("assets.rs"), list).unwrap();
}
