// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Stored API-key hashes, tagged with their algorithm.
//!
//! `NALUFX_API_KEY_SHA256` lists entries as `sha256:<hex>` or
//! `sha512:<hex>`; a bare 64-character hex entry is SHA-256, as before.
//! The tag lets an operator move keys to another algorithm one at a time
//! if SHA-256 ever needs replacing, with old and new entries side by side.

use sha2::{Digest, Sha256, Sha512};
use subtle::{Choice, ConditionallySelectable, ConstantTimeEq};

/// A stored hash of an API key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyHash {
    /// SHA-256, 32 bytes.
    Sha256([u8; 32]),
    /// SHA-512, 64 bytes.
    Sha512([u8; 64]),
}

/// The algorithm names an entry may carry, in the order they are tried.
pub const ALGORITHMS: [&str; 2] = ["sha256", "sha512"];

/// A presented key, hashed once with every supported algorithm.
#[derive(Clone, Copy, Debug)]
pub struct Presented {
    sha256: [u8; 32],
    sha512: [u8; 64],
}

impl Presented {
    /// Hashes `key` with every supported algorithm.
    #[must_use]
    pub fn new(key: &str) -> Self {
        Self { sha256: Sha256::digest(key).into(), sha512: Sha512::digest(key).into() }
    }

    /// The key's SHA-256: its identity for rate limiting, whatever
    /// algorithm its stored entry uses.
    #[must_use]
    pub const fn sha256(&self) -> &[u8; 32] {
        &self.sha256
    }
}

impl KeyHash {
    /// Parses one entry: `sha256:<hex>`, `sha512:<hex>`, or bare hex
    /// (SHA-256).
    ///
    /// # Errors
    ///
    /// A description naming the entry if the algorithm is unknown, the
    /// value is not hex, or its length does not match the algorithm.
    pub fn parse(entry: &str) -> Result<Self, String> {
        let (algorithm, hex_value) = entry.split_once(':').unwrap_or(("sha256", entry));
        let bytes = hex::decode(hex_value).map_err(|_| format!("`{entry}` is not hex"))?;
        let wrong = |len: usize| format!("`{entry}` is not a {len}-character {algorithm} hash");
        match algorithm {
            "sha256" => <[u8; 32]>::try_from(bytes).map(Self::Sha256).map_err(|_| wrong(64)),
            "sha512" => <[u8; 64]>::try_from(bytes).map(Self::Sha512).map_err(|_| wrong(128)),
            other => Err(format!(
                "`{entry}` uses `{other}`; the algorithms are {}",
                ALGORITHMS.join(", ")
            )),
        }
    }

    /// The entry for `key` hashed with SHA-256.
    #[must_use]
    pub fn sha256_of(key: &str) -> Self {
        Self::Sha256(Sha256::digest(key).into())
    }

    /// The entry for `key` hashed with SHA-512.
    #[must_use]
    pub fn sha512_of(key: &str) -> Self {
        Self::Sha512(Sha512::digest(key).into())
    }

    /// The key's id in logs, the audit log and `nalufx config check`:
    /// the first 8 hex characters of the stored hash.
    #[must_use]
    pub fn id(&self) -> String {
        match self {
            Self::Sha256(h) => hex::encode(&h[..4]),
            Self::Sha512(h) => hex::encode(&h[..4]),
        }
    }

    /// Whether `presented` is this entry's key, in constant time.
    fn matches(&self, presented: &Presented) -> Choice {
        match self {
            Self::Sha256(h) => h.ct_eq(&presented.sha256),
            Self::Sha512(h) => h.ct_eq(&presented.sha512),
        }
    }
}

/// The id of the stored entry `presented` matches, if any. Every entry is
/// compared, in time that depends only on how many there are, so the
/// comparison does not reveal which entry matched or how close a key was.
#[must_use]
pub fn find(hashes: &[KeyHash], presented: &Presented) -> Option<String> {
    let mut found = Choice::from(0);
    let mut index = 0_u64;
    for (i, hash) in (0_u64..).zip(hashes) {
        let hit = hash.matches(presented);
        index = u64::conditional_select(&index, &i, hit);
        found |= hit;
    }
    let at = usize::try_from(index).ok()?;
    bool::from(found).then(|| hashes.get(at).map(KeyHash::id)).flatten()
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    // printf %s test | sha256sum ; printf %s test | sha512sum
    const TEST_SHA256: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";
    const TEST_SHA512: &str = "ee26b0dd4af7e749aa1a8ee3c10ae9923f618980772e473f8819a5d4940e0db27ac185f8a0e1d5f84f88bc887fd67b143732c304cc5fa9ad8e6f57f50028a8ff";

    #[test]
    fn entries_parse_with_or_without_their_algorithm() {
        assert_eq!(KeyHash::parse(TEST_SHA256), Ok(KeyHash::sha256_of("test")));
        assert_eq!(
            KeyHash::parse(&format!("sha256:{TEST_SHA256}")),
            Ok(KeyHash::sha256_of("test"))
        );
        assert_eq!(
            KeyHash::parse(&format!("sha512:{TEST_SHA512}")),
            Ok(KeyHash::sha512_of("test"))
        );
    }

    #[test]
    fn a_bad_entry_says_what_is_wrong() {
        let unknown = KeyHash::parse(&format!("md5:{TEST_SHA256}")).unwrap_err();
        assert!(unknown.contains("`md5`") && unknown.contains("sha256, sha512"), "{unknown}");
        let short = KeyHash::parse(&format!("sha512:{TEST_SHA256}")).unwrap_err();
        assert!(short.contains("128-character sha512"), "{short}");
        assert!(KeyHash::parse("not-hex").unwrap_err().contains("not hex"));
    }

    #[test]
    fn a_key_matches_its_own_entry_in_either_algorithm() {
        let stored = [KeyHash::sha256_of("alpha"), KeyHash::sha512_of("beta")];
        assert_eq!(find(&stored, &Presented::new("alpha")), Some(stored[0].id()));
        assert_eq!(find(&stored, &Presented::new("beta")), Some(stored[1].id()));
        assert_eq!(find(&stored, &Presented::new("gamma")), None);
        assert_eq!(find(&[], &Presented::new("alpha")), None);
    }

    #[test]
    fn an_id_is_the_start_of_the_stored_hash() {
        assert_eq!(KeyHash::sha256_of("test").id(), "9f86d081");
        assert_eq!(KeyHash::sha512_of("test").id(), "ee26b0dd");
        assert_eq!(
            Presented::new("test").sha256(),
            &<[u8; 32]>::try_from(hex::decode(TEST_SHA256).unwrap()).unwrap()
        );
    }
}
