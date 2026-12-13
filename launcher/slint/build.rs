//! Compiles the screens. Debug info stays on: the focus core finds the
//! focusable items and their rectangles in the live element tree
//! (src/core/walk.rs), which needs the element names it carries.
//!
//! `ui/app.slint` imports `pack-host.slint` from an include folder: an empty
//! stand-in by default, or (feature `shell-packs`, spike 0.14) a
//! `ComponentContainer` for a shell pack. That one is an experimental Slint
//! element, switched on by the project file in ui/pack-host/on.
//!
//! On Windows it also puts Tenfoot's icon (assets/logo/tenfoot.ico) into
//! tenfoot.exe, for Explorer, shortcuts and the installed-apps list. Without
//! the Windows SDK's resource compiler the program is built without it.

fn main() {
    embed_icon();
    let config = slint_build::CompilerConfiguration::new().with_debug_info(true);
    if std::env::var_os("CARGO_FEATURE_SHELL_PACKS").is_some() {
        println!("cargo:rerun-if-changed=ui/pack-host/on");
        slint_build::compile_with_config("ui/pack-host/on", config).expect("the Slint screens did not compile");
    } else {
        let config = config.with_include_paths(vec!["ui/pack-host/off".into()]);
        slint_build::compile_with_config("ui/app.slint", config).expect("the Slint screens did not compile");
    }
}

/// Compiles a one-line resource file with `rc.exe` and links it into tenfoot.exe.
fn embed_icon() {
    let icon = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/logo/tenfoot.ico");
    println!("cargo:rerun-if-changed={}", icon.display());
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc")
    {
        return;
    }
    let Some(rc) = find_rc() else {
        println!("cargo:warning=rc.exe (Windows SDK) not found: tenfoot.exe is built without its icon");
        return;
    };
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    let (script, res) = (out.join("tenfoot.rc"), out.join("tenfoot.res"));
    let icon = icon.canonicalize().unwrap_or(icon);
    let line = format!("1 ICON \"{}\"\n", icon.display().to_string().trim_start_matches(r"\\?\").replace('\\', "\\\\"));
    let made = std::fs::write(&script, line).is_ok()
        && std::process::Command::new(&rc)
            .arg("/nologo")
            .arg("/fo")
            .arg(&res)
            .arg(&script)
            .status()
            .is_ok_and(|s| s.success());
    if made {
        println!("cargo:rustc-link-arg-bin=tenfoot={}", res.display());
    } else {
        println!("cargo:warning=rc.exe could not compile the icon: tenfoot.exe is built without it");
    }
}

/// `RC` if set, else the newest x64 rc.exe of the Windows 10/11 SDK.
fn find_rc() -> Option<std::path::PathBuf> {
    if let Some(rc) = std::env::var_os("RC") {
        return Some(rc.into());
    }
    let kits = std::path::Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut versions: Vec<_> = std::fs::read_dir(kits).ok()?.filter_map(Result::ok).map(|e| e.path()).collect();
    versions.sort();
    versions.into_iter().rev().map(|v| v.join(r"x64\rc.exe")).find(|rc| rc.exists())
}
