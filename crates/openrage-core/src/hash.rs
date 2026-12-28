// Names go in. Occasionally two come out wearing the same number.
//! Jenkins one-at-a-time hash, as used across Rage asset name tables.
//!
//! Publicly documented in GTA/RDR modding references (same algorithm family as
//! the classic Jenkins OAAT hash). Rage typically lowercases ASCII names first.

/// Compute the Jenkins one-at-a-time hash of raw bytes.
pub fn jenkins(bytes: &[u8]) -> u32 {
    let mut hash: u32 = 0;
    for &b in bytes {
        hash = hash.wrapping_add(u32::from(b));
        hash = hash.wrapping_add(hash << 10);
        hash ^= hash >> 6;
    }
    hash = hash.wrapping_add(hash << 3);
    hash ^= hash >> 11;
    hash = hash.wrapping_add(hash << 15);
    hash
}

/// Hash an ASCII name the way Rage name tables usually do: lowercase, then OAAT.
pub fn jenkins_lowercase(name: &str) -> u32 {
    let lower: Vec<u8> = name.bytes().map(|b| b.to_ascii_lowercase()).collect();
    jenkins(&lower)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_empty() {
        assert_eq!(jenkins(b""), 0);
    }

    #[test]
    fn lowercase_differs_from_raw_case() {
        let a = jenkins(b"Foo");
        let b = jenkins_lowercase("Foo");
        let c = jenkins(b"foo");
        assert_ne!(a, b);
        assert_eq!(b, c);
    }
}
