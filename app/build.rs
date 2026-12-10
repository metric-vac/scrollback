fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    // web/gl.js and web/site.js supply miniquad's and our own imports at load time.
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("wasm32") {
        println!("cargo::rustc-link-arg-bins=--allow-undefined");
    }
}
