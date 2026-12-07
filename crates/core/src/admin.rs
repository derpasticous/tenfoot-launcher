//! The 4-digit admin code (shell mode's admin menu, settings, the setup
//! wizard). Stored in `config.json` `adminCodeHash` as
//! `sha256:<salt hex>:<hex of SHA-256(salt + code)>`, where the salt is hashed
//! as its hex text. `launcher/src-tauri/src/home.rs` (`code_matches`) checks
//! the same format.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};

use sha2::{Digest, Sha256};

/// True for exactly four digits.
pub fn is_valid_code(code: &str) -> bool {
    code.len() == 4 && code.bytes().all(|b| b.is_ascii_digit())
}

/// The stored form for `code` with this salt.
pub fn hash_code_with_salt(code: &str, salt: &str) -> String {
    let digest = Sha256::digest(format!("{salt}{code}").as_bytes());
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    format!("sha256:{salt}:{hex}")
}

/// The stored form for `code` with a fresh 16-byte salt.
pub fn hash_code(code: &str) -> Result<String, String> {
    if !is_valid_code(code) {
        return Err("The code must be four digits.".into());
    }
    Ok(hash_code_with_salt(code, &new_salt()))
}

/// True when `code` matches the stored form.
pub fn code_matches(stored: &str, code: &str) -> bool {
    let mut parts = stored.splitn(3, ':');
    let (Some("sha256"), Some(salt), Some(_)) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    is_valid_code(code) && hash_code_with_salt(code, salt).eq_ignore_ascii_case(stored)
}

/// 16 random bytes as hex. `RandomState` keys come from the operating
/// system's random source, which is enough for a salt (no extra crate).
fn new_salt() -> String {
    (0..2)
        .map(|i: u64| {
            let mut h = RandomState::new().build_hasher();
            h.write_u64(i);
            format!("{:016x}", h.finish())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_and_check() {
        let stored = hash_code("1234").unwrap();
        let parts: Vec<&str> = stored.split(':').collect();
        assert_eq!(parts[0], "sha256");
        assert_eq!(parts[1].len(), 32);
        assert!(parts[1].bytes().all(|b| b.is_ascii_hexdigit()));
        assert_eq!(parts[2].len(), 64);
        assert!(code_matches(&stored, "1234"));
        assert!(!code_matches(&stored, "1235"));
        assert!(!code_matches(&stored, "12345"));
        assert!(!code_matches("plain1234", "1234"));
        assert_ne!(hash_code("1234").unwrap(), stored, "a fresh salt each time");
        assert!(hash_code("12a4").is_err());
    }

    /// The same digest the UI side (`home.rs::code_matches`) computes.
    #[test]
    fn known_vector() {
        // SHA-256("00ff" + "1234")
        let stored = hash_code_with_salt("1234", "00ff");
        assert_eq!(stored, "sha256:00ff:60dfb59aeea14604cda73d3d6d1d95f4fbf93cb8dad2d5d4b4ae93ae28c4e330");
        assert!(code_matches(&stored, "1234"));
    }
}
