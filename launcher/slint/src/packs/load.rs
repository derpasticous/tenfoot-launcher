//! Loading a shell pack (spike 0.14): the folder's limits and pack.json, the
//! source rules (scan.rs), then slint-interpreter compiles a small root file
//! the core writes around the pack's component:
//!
//! ```slint
//! import { Home } from "<pack>/shell.slint";
//! import { Tokens, HomeData, ShellApi } from "@tenfoot";
//! import { Focus, Diagnostics } from "@tenfoot-core";
//! export { Tokens, HomeData, ShellApi, Focus, Diagnostics }
//! export component PackRoot inherits Window { Home { .. } }
//! ```
//!
//! The root exports the core's globals so Rust can reach them in the pack;
//! the pack itself can only import "@tenfoot". The API's .slint files are
//! built into tenfoot.exe and served from a folder that does not exist on
//! disk; every other file the compiler asks for must be inside the pack.

use std::future::Future;
use std::path::{Component, Path, PathBuf};
use std::pin::pin;
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

use slint_interpreter::{Compiler, ComponentDefinition, DiagnosticLevel, Value};

use super::manifest::{self, Choices, Manifest};
use super::scan;

/// The name of the root component the core writes around a pack.
pub const ROOT: &str = "PackRoot";

/// The API's own files, built in: (path under the virtual `ui` folder, source).
const API_FILES: &[(&str, &str)] = &[
    ("pack-api/tenfoot.slint", include_str!("../../ui/pack-api/tenfoot.slint")),
    ("pack-api/core.slint", include_str!("../../ui/pack-api/core.slint")),
    ("tokens.slint", include_str!("../../ui/tokens.slint")),
    ("core/focus.slint", include_str!("../../ui/core/focus.slint")),
    ("core/widgets.slint", include_str!("../../ui/core/widgets.slint")),
    ("core/data.slint", include_str!("../../ui/core/data.slint")),
];

/// A pack that passed the rules and compiled.
pub struct LoadedPack {
    pub folder: PathBuf,
    pub manifest: Manifest,
    pub definition: ComponentDefinition,
    /// Every setting and slot with its value (PackSettings).
    pub settings: Vec<(String, Value)>,
    /// Checking the files and compiling (the root, the API and the pack).
    pub check_time: Duration,
    pub compile_time: Duration,
    pub warnings: Vec<String>,
}

/// `..` and `.` removed without touching the disk (the API folder is virtual).
pub fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

/// Where the API's files seem to be: a folder next to the program that is
/// never read from disk (the file loader serves them from `API_FILES`).
fn api_ui_folder() -> PathBuf {
    let base =
        std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_else(std::env::temp_dir);
    base.join("tenfoot-pack-api-built-in").join("ui")
}

fn api_file(relative: &Path) -> Option<&'static str> {
    let rel = relative.to_string_lossy().replace('\\', "/");
    API_FILES.iter().find(|(p, _)| *p == rel).map(|(_, s)| *s)
}

/// What the compiler gets for a file: the API's built-in source, `None`
/// (read it from disk) for a file inside the pack, an error for anything else.
fn answer(api: &Path, pack: &Path, path: &Path) -> Option<std::io::Result<String>> {
    let path = normalize(path);
    if let Ok(relative) = path.strip_prefix(api) {
        let found = api_file(relative).map(str::to_owned);
        return Some(
            found.ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "not part of the pack API")),
        );
    }
    if path.starts_with(pack) {
        return None;
    }
    Some(Err(std::io::Error::new(
        std::io::ErrorKind::PermissionDenied,
        format!("{}: a shell pack may only use its own files and \"@tenfoot\"", path.display()),
    )))
}

/// The compiler is async only when a file loader is; ours always answers at
/// once, so polling until ready never waits.
fn run_now<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(out) = future.as_mut().poll(&mut cx) {
            return out;
        }
        std::thread::yield_now();
    }
}

fn root_source(shell: &Path, m: &Manifest) -> String {
    let shell = shell.to_string_lossy().replace('\\', "/");
    let component = &m.component;
    let has_settings = !m.settings.is_empty() || !m.slots.is_empty();
    let settings = manifest::SETTINGS_GLOBAL;
    let (import_settings, export_settings) = if has_settings {
        (format!("import {{ {settings} }} from \"{shell}\";\n"), format!(", {settings}"))
    } else {
        (String::new(), String::new())
    };
    format!(
        "import {{ {component} }} from \"{shell}\";\n{import_settings}\
         import {{ Tokens, HomeData, ShellApi }} from \"@tenfoot\";\n\
         import {{ Focus, Diagnostics }} from \"@tenfoot-core\";\n\
         export {{ Tokens, HomeData, ShellApi, Focus, Diagnostics{export_settings} }}\n\
         export component {ROOT} inherits Window {{\n\
             background: transparent;\n\
             {component} {{ width: parent.width; height: parent.height; }}\n\
         }}\n"
    )
}

/// Checks and compiles the pack in `folder`. On failure: every problem, in
/// plain words, so the caller can print them and fall back to a built-in shell.
pub fn load(folder: &Path, choices: &Choices) -> Result<LoadedPack, Vec<String>> {
    let started = Instant::now();
    let folder = std::path::absolute(folder).map_err(|e| vec![format!("{}: {e}", folder.display())])?;
    let folder = normalize(&folder);
    if !folder.is_dir() {
        return Err(vec![format!("{} is not a folder", folder.display())]);
    }
    let files = scan::list_files(&folder)?;
    let manifest = manifest::read(&folder.join("pack.json"))?;
    let shell = folder.join("shell.slint");
    let mut problems = Vec::new();
    if !shell.is_file() {
        problems.push("the pack has no shell.slint".to_string());
    }
    for file in &files.slint {
        match std::fs::read_to_string(file) {
            Ok(source) => problems.extend(scan::check_source(&folder, file, &source)),
            Err(e) => problems.push(format!("{}: {e}", file.display())),
        }
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    let check_time = started.elapsed();

    let started = Instant::now();
    let api = api_ui_folder();
    let mut compiler = Compiler::default();
    // Element names in the pack, for the self-check's look at the focus ring.
    compiler.compiler_configuration(i_slint_core::InternalToken).debug_info = true;
    compiler.set_library_paths(
        [
            ("tenfoot".to_string(), api.join("pack-api").join("tenfoot.slint")),
            ("tenfoot-core".to_string(), api.join("pack-api").join("core.slint")),
        ]
        .into(),
    );
    let (api_for_loader, pack_for_loader) = (api.clone(), folder.clone());
    compiler.set_file_loader(move |path| {
        let reply = answer(&api_for_loader, &pack_for_loader, path);
        Box::pin(std::future::ready(reply))
    });
    let source = root_source(&shell, &manifest);
    let result = run_now(compiler.build_from_source(source, api.join("pack-root.slint")));
    let compile_time = started.elapsed();

    let mut warnings = Vec::new();
    for d in result.diagnostics() {
        match d.level() {
            DiagnosticLevel::Error => problems.push(d.to_string()),
            // The built-in screens are compiled without an edition too (Slint 1.18 behaviour).
            _ if d.message().starts_with("No edition is set") => {}
            _ => warnings.push(d.to_string()),
        }
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    let Some(definition) = result.component(ROOT) else {
        return Err(vec![format!("shell.slint does not export the component {}", manifest.component)]);
    };
    manifest::check_against(&manifest, &definition)?;
    let settings = manifest::values(&manifest, choices)?;
    Ok(LoadedPack { folder, manifest, definition, settings, check_time, compile_time, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_loader_serves_the_api_and_refuses_files_outside_the_pack() {
        let api = PathBuf::from("C:/x/api/ui");
        let pack = PathBuf::from("C:/packs/mine");
        assert!(matches!(answer(&api, &pack, Path::new("C:/x/api/ui/pack-api/tenfoot.slint")), Some(Ok(_))));
        assert!(matches!(answer(&api, &pack, Path::new("C:/x/api/ui/core/../tokens.slint")), Some(Ok(_))));
        assert!(matches!(answer(&api, &pack, Path::new("C:/x/api/ui/screens/settings/screen.slint")), Some(Err(_))));
        assert!(answer(&api, &pack, Path::new("C:/packs/mine/parts/tile.slint")).is_none());
        assert!(matches!(answer(&api, &pack, Path::new("C:/packs/mine/../other/x.slint")), Some(Err(_))));
        assert!(matches!(answer(&api, &pack, Path::new("C:/Windows/x.slint")), Some(Err(_))));
    }
}
