//! Bech32 (BIP173) encoding for segwit v0 addresses.
//!
//! Encode-only and P2WPKH-only: v1 of this app produces 20-byte witness
//! programs exclusively. Bech32m (BIP350, taproot) is intentionally absent.

/// Encoded length of a P2WPKH address with a 2-character HRP:
/// hrp(2) + separator(1) + witness version(1) + 32 data chars + 6 checksum.
pub const P2WPKH_ADDRESS_LEN: usize = 42;

const CHARSET: &[u8; 32] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";
const GENERATOR: [u32; 5] = [
    0x3b6a_57b2,
    0x2650_8e6d,
    0x1ea1_19fa,
    0x3d42_33dd,
    0x2a14_62b3,
];

fn polymod_step(checksum: u32, value: u8) -> u32 {
    let top = checksum >> 25;
    let mut checksum = ((checksum & 0x01ff_ffff) << 5) ^ u32::from(value);
    for (bit, generator) in GENERATOR.iter().enumerate() {
        if (top >> bit) & 1 == 1 {
            checksum ^= generator;
        }
    }
    checksum
}

/// Encodes a 20-byte witness program as a v0 segwit address.
/// `hrp` must be lowercase ("bc" or "tb"); output is always lowercase.
pub fn encode_p2wpkh(hrp: &[u8; 2], program: &[u8; 20], out: &mut [u8; P2WPKH_ADDRESS_LEN]) {
    // Regroup 8-bit bytes into 5-bit values; 160 bits packs exactly into 32
    // values, so no padding case exists. Data part = witness version 0 + 32.
    let mut data = [0u8; 33];
    let mut data_len = 1;
    let mut accumulator: u32 = 0;
    let mut bits: u32 = 0;
    for &byte in program {
        accumulator = (accumulator << 8) | u32::from(byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            data[data_len] = ((accumulator >> bits) & 31) as u8;
            data_len += 1;
        }
    }
    debug_assert_eq!(data_len, 33);

    let mut checksum: u32 = 1;
    for &byte in hrp {
        checksum = polymod_step(checksum, byte >> 5);
    }
    checksum = polymod_step(checksum, 0);
    for &byte in hrp {
        checksum = polymod_step(checksum, byte & 31);
    }
    for &value in &data[..data_len] {
        checksum = polymod_step(checksum, value);
    }
    for _ in 0..6 {
        checksum = polymod_step(checksum, 0);
    }
    checksum ^= 1; // bech32 (not bech32m) final constant

    let mut len = 0;
    for &byte in hrp {
        out[len] = byte;
        len += 1;
    }
    out[len] = b'1';
    len += 1;
    for &value in &data[..data_len] {
        out[len] = CHARSET[value as usize];
        len += 1;
    }
    for index in 0..6 {
        let value = (checksum >> (5 * (5 - index))) & 31;
        out[len] = CHARSET[value as usize];
        len += 1;
    }
    debug_assert_eq!(len, P2WPKH_ADDRESS_LEN);
}

#[cfg(test)]
mod tests {
    use super::{encode_p2wpkh, P2WPKH_ADDRESS_LEN};

    // BIP173's canonical P2WPKH example program:
    // hash160 of the compressed secp256k1 generator point.
    const PROGRAM: [u8; 20] = [
        0x75, 0x1e, 0x76, 0xe8, 0x19, 0x91, 0x96, 0xd4, 0x54, 0x94, 0x1c, 0x45, 0xd1, 0xb3, 0xa3,
        0x23, 0xf1, 0x43, 0x3b, 0xd6,
    ];

    #[test]
    fn encodes_bip173_mainnet_example() {
        let mut out = [0u8; P2WPKH_ADDRESS_LEN];
        encode_p2wpkh(b"bc", &PROGRAM, &mut out);
        assert_eq!(
            core::str::from_utf8(&out).unwrap(),
            "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4"
        );
    }

    #[test]
    fn encodes_bip173_testnet_example() {
        let mut out = [0u8; P2WPKH_ADDRESS_LEN];
        encode_p2wpkh(b"tb", &PROGRAM, &mut out);
        assert_eq!(
            core::str::from_utf8(&out).unwrap(),
            "tb1qw508d6qejxtdg4y5r3zarvary0c5xw7kxpjzsx"
        );
    }
}
