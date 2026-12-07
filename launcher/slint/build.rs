//! Compiles the screens. Debug info stays on: the focus core finds the
//! focusable items and their rectangles in the live element tree
//! (src/core/walk.rs), which needs the element names it carries.

fn main() {
    let config = slint_build::CompilerConfiguration::new().with_debug_info(true);
    slint_build::compile_with_config("ui/app.slint", config).expect("the Slint screens did not compile");
}
