//! Base58Check decoding for extended public key import.
//!
//! Decode-only: this app never re-encodes base58 material. Fixed buffers,
//! no heap.

use crate::hashes;

/// Maximum bytes a decoded base58 payload may occupy. Extended public keys
/// decode to 78 bytes plus a 4-byte checksum; allow a little headroom so
/// oversized input fails with a clear error instead of silent truncation.
pub const MAX_DECODED: usize = 90;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Base58Error {
    InvalidCharacter,
    TooLong,
    TooShort,
    BadChecksum,
}

const ALPHABET: &[u8; 58] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";

fn digit_value(byte: u8) -> Option<u32> {
    // Linear scan keeps the mapping auditable; inputs are short.
    ALPHABET.iter().position(|&c| c == byte).map(|i| i as u32)
}

/// Decodes base58 `input` into `out` big-endian, returning the byte length.
pub fn decode(input: &[u8], out: &mut [u8; MAX_DECODED]) -> Result<usize, Base58Error> {
    let mut limbs = [0u8; MAX_DECODED]; // little-endian accumulator
    let mut limb_len = 0usize;
    let mut leading_zeros = 0usize;
    let mut seen_nonzero_digit = false;

    for &byte in input {
        let digit = digit_value(byte).ok_or(Base58Error::InvalidCharacter)?;

        if !seen_nonzero_digit {
            if digit == 0 {
                // Leading '1' characters encode literal zero bytes.
                leading_zeros += 1;
                continue;
            }
            seen_nonzero_digit = true;
        }

        let mut carry = digit;
        for limb in limbs.iter_mut().take(limb_len) {
            let value = (*limb as u32) * 58 + carry;
            *limb = (value & 0xff) as u8;
            carry = value >> 8;
        }
        while carry > 0 {
            if limb_len >= MAX_DECODED {
                return Err(Base58Error::TooLong);
            }
            limbs[limb_len] = (carry & 0xff) as u8;
            carry >>= 8;
            limb_len += 1;
        }
    }

    let total = leading_zeros + limb_len;
    if total > out.len() {
        return Err(Base58Error::TooLong);
    }

    out[..leading_zeros].fill(0);
    for index in 0..limb_len {
        out[leading_zeros + index] = limbs[limb_len - 1 - index];
    }

    Ok(total)
}

/// Decodes base58check `input` into `out`, verifying the double-SHA256
/// checksum. Returns the payload length (checksum stripped).
pub fn decode_check(input: &[u8], out: &mut [u8; MAX_DECODED]) -> Result<usize, Base58Error> {
    let total = decode(input, out)?;
    if total < 5 {
        return Err(Base58Error::TooShort);
    }

    let payload_len = total - 4;
    let checksum = hashes::sha256d(&out[..payload_len]);
    if checksum[..4] != out[payload_len..total] {
        return Err(Base58Error::BadChecksum);
    }

    Ok(payload_len)
}

#[cfg(test)]
mod tests {
    use super::{decode, decode_check, Base58Error, MAX_DECODED};

    // BIP32 test vector 1, chain m.
    const TV1_MASTER_XPUB: &str = "xpub661MyMwAqRbcFtXgS5sYJABqqG9YLmC4Q1Rdap9gSE8NqtwybGhePY2gZ29ESFjqJoCu1Rupje8YtGqsefD265TMg7usUDFdp6W1EGMcet8";

    #[test]
    fn decodes_known_xpub_with_valid_checksum() {
        let mut out = [0u8; MAX_DECODED];
        let len = decode_check(TV1_MASTER_XPUB.as_bytes(), &mut out).unwrap();
        assert_eq!(len, 78);
        // Mainnet xpub version bytes.
        assert_eq!(&out[..4], &[0x04, 0x88, 0xb2, 0x1e]);
    }

    #[test]
    fn rejects_corrupted_checksum() {
        // Swap the final character for a different alphabet character.
        let mut corrupted = [0u8; 128];
        let input = TV1_MASTER_XPUB.as_bytes();
        corrupted[..input.len()].copy_from_slice(input);
        corrupted[input.len() - 1] = if input[input.len() - 1] == b'9' { b'8' } else { b'9' };

        let mut out = [0u8; MAX_DECODED];
        assert_eq!(
            decode_check(&corrupted[..input.len()], &mut out),
            Err(Base58Error::BadChecksum)
        );
    }

    #[test]
    fn rejects_characters_outside_alphabet() {
        let mut out = [0u8; MAX_DECODED];
        for bad in [b'0', b'O', b'I', b'l', b'+', b' '] {
            assert_eq!(
                decode_check(&[b'x', bad], &mut out),
                Err(Base58Error::InvalidCharacter)
            );
        }
    }

    #[test]
    fn preserves_leading_zero_bytes() {
        let mut out = [0u8; MAX_DECODED];
        let len = decode(b"111", &mut out).unwrap();
        assert_eq!(len, 3);
        assert_eq!(&out[..3], &[0, 0, 0]);
    }

    #[test]
    fn rejects_too_short_checked_input() {
        let mut out = [0u8; MAX_DECODED];
        assert_eq!(decode_check(b"21", &mut out), Err(Base58Error::TooShort));
    }
}
