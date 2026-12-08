//! A release build for publishing (`TENFOOT_RELEASE=1`, set by
//! `npm run dist -- -Release` and `installer\build.ps1 -Release`) must carry
//! the owner's release key, not the placeholder: such a build could never
//! update itself. Other builds (development, tests) keep the placeholder.

fn main() {
    let key_file = "src/update/release-key.pub";
    println!("cargo:rerun-if-changed={key_file}");
    println!("cargo:rerun-if-env-changed=TENFOOT_RELEASE");
    if std::env::var("TENFOOT_RELEASE").as_deref() != Ok("1") {
        return;
    }
    let text = std::fs::read_to_string(key_file).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    // A minisign public key: a comment line, then 56 base64 characters.
    let looks_real = !text.contains("PLACEHOLDER")
        && lines.len() >= 2
        && lines[0].starts_with("untrusted comment:")
        && lines[1].trim().len() == 56;
    if !looks_real {
        panic!(
            "MISSING: the release signing key in crates/launcherd/{key_file}  How to fix: put the owner's \
             minisign.pub there (docs/releasing.md); a release build with the placeholder could never update itself"
        );
    }
}
