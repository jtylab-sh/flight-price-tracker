use sha2::{Digest, Sha256};

use crate::error::AppError;

/// `N` random bytes from the operating system, as lowercase hex.
pub fn random_hex<const N: usize>() -> Result<String, AppError> {
    let mut bytes = [0_u8; N];
    getrandom::fill(&mut bytes).map_err(|error| AppError::Internal(error.into()))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

pub fn sha256(text: &str) -> [u8; 32] {
    Sha256::digest(text.as_bytes()).into()
}

/// Compares two digests in constant time, so the time taken says nothing
/// about how much of a guess was right.
pub fn digests_match(a: &[u8; 32], b: &[u8; 32]) -> bool {
    a.iter().zip(b).fold(0, |diff, (x, y)| diff | (x ^ y)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_hex_has_two_digits_per_byte() {
        let hex = random_hex::<8>().unwrap();
        assert_eq!(hex.len(), 16);
        assert!(hex.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(hex, random_hex::<8>().unwrap());
    }

    #[test]
    fn digests_match_only_when_equal() {
        assert!(digests_match(&sha256("a"), &sha256("a")));
        assert!(!digests_match(&sha256("a"), &sha256("b")));
    }
}
