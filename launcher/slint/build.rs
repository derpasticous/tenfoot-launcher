//! Compiles the screens. Debug info stays on: the focus core finds the
//! focusable items and their rectangles in the live element tree
//! (src/core/walk.rs), which needs the element names it carries.
//!
//! `ui/app.slint` imports `pack-host.slint` from an include folder: an empty
//! stand-in by default, or (feature `shell-packs`, spike 0.14) a
//! `ComponentContainer` for a shell pack. That one is an experimental Slint
//! element, switched on by the project file in ui/pack-host/on.

fn main() {
    let config = slint_build::CompilerConfiguration::new().with_debug_info(true);
    if std::env::var_os("CARGO_FEATURE_SHELL_PACKS").is_some() {
        println!("cargo:rerun-if-changed=ui/pack-host/on");
        slint_build::compile_with_config("ui/pack-host/on", config).expect("the Slint screens did not compile");
    } else {
        let config = config.with_include_paths(vec!["ui/pack-host/off".into()]);
        slint_build::compile_with_config("ui/app.slint", config).expect("the Slint screens did not compile");
    }
}
