// The self-contained MinGW shipped with the `x86_64-pc-windows-gnu` Rust toolchain
// lacks `libimm32.a`, which miniquad links against. We ship the import library
// (taken from the MIT/Apache-2.0 `winapi-x86_64-pc-windows-gnu` crate) in lib/gnu.
fn main() {
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if os == "windows" && env == "gnu" {
        let dir = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("lib/gnu");
        println!("cargo:rustc-link-search=native={}", dir.display());
    }
    println!("cargo:rerun-if-changed=build.rs");
}
