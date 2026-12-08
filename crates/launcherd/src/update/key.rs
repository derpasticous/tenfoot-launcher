//! The release public key built into launcherd (`release-key.pub`, a
//! `minisign.pub` file). The private key is the owner's, offline, never in the
//! repository (docs/releasing.md).
//!
//! Until the owner puts the real key in, the file is a clearly marked
//! placeholder: such a build cannot update itself ([`release_key`] is `None`),
//! and a release build refuses to compile with it (`build.rs`, when
//! `TENFOOT_RELEASE=1`, which `npm run dist -- -Release` sets).

/// The file's text, exactly as committed.
pub const RELEASE_KEY: &str = include_str!("release-key.pub");

/// True for the placeholder (or anything that is not a minisign public key).
pub fn key_is_placeholder(text: &str) -> bool {
    text.contains("PLACEHOLDER") || minisign_verify::PublicKey::decode(text).is_err()
}

/// The built-in key, or `None` in a build without one.
pub fn release_key() -> Option<&'static str> {
    (!key_is_placeholder(RELEASE_KEY)).then_some(RELEASE_KEY)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_committed_placeholder_is_recognized() {
        // The committed file is either the marked placeholder or a real key.
        assert_eq!(release_key().is_none(), RELEASE_KEY.contains("PLACEHOLDER"));
        assert!(key_is_placeholder("untrusted comment: PLACEHOLDER\n"));
        assert!(key_is_placeholder("untrusted comment: x\nnot base64\n"));
    }
}
