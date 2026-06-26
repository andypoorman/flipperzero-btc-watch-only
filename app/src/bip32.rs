//! BIP32 extended public keys: parsing, validation, and public-only child
//! derivation (CKDpub).
//!
//! This module deliberately has no concept of a private key. Hardened
//! derivation is impossible from public data and is rejected.

use k256::elliptic_curve::group::Group;
use k256::elliptic_curve::ff::PrimeField;
use k256::elliptic_curve::sec1::{FromEncodedPoint, ToEncodedPoint};
use k256::{AffinePoint, EncodedPoint, FieldBytes, ProjectivePoint, Scalar};

use crate::base58::{self, Base58Error};
use crate::hashes;

/// Serialized extended key length (version through public key).
pub const RAW_LEN: usize = 78;
/// Longest base58 string form we accept for an extended public key.
pub const STRING_MAX: usize = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Network {
    Mainnet,
    Testnet,
}

/// Script family implied by the SLIP-132 version prefix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptKind {
    /// xpub/tpub: generic BIP32; script intent must come from context.
    Generic,
    /// ypub/upub: BIP49 wrapped segwit.
    P2shP2wpkh,
    /// zpub/vpub: BIP84 native segwit.
    P2wpkh,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum XpubError {
    Base58(Base58Error),
    WrongLength,
    /// Version bytes are not a known *public* key prefix. Private extended
    /// keys (xprv/zprv/...) land here by design.
    UnknownVersion,
    InvalidPublicKey,
    InvalidStructure,
    HardenedChild,
    InvalidChildKey,
    DepthExhausted,
}

/// SLIP-132 version bytes for the extended *public* key forms we accept.
const VERSIONS: &[(u32, Network, ScriptKind)] = &[
    (0x0488_b21e, Network::Mainnet, ScriptKind::Generic),    // xpub
    (0x049d_7cb2, Network::Mainnet, ScriptKind::P2shP2wpkh), // ypub
    (0x04b2_4746, Network::Mainnet, ScriptKind::P2wpkh),     // zpub
    (0x0435_87cf, Network::Testnet, ScriptKind::Generic),    // tpub
    (0x044a_5262, Network::Testnet, ScriptKind::P2shP2wpkh), // upub
    (0x045f_1cf6, Network::Testnet, ScriptKind::P2wpkh),     // vpub
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExtendedPubKey {
    pub network: Network,
    pub script: ScriptKind,
    pub depth: u8,
    pub parent_fingerprint: [u8; 4],
    pub child_number: u32,
    pub chain_code: [u8; 32],
    pub public_key: [u8; 33],
}

impl ExtendedPubKey {
    /// Const-init placeholder for static storage. The all-zero public key is
    /// not a valid curve point; any attempt to derive from it fails cleanly
    /// rather than producing an address.
    pub const PLACEHOLDER: Self = Self {
        network: Network::Mainnet,
        script: ScriptKind::Generic,
        depth: 0,
        parent_fingerprint: [0; 4],
        child_number: 0,
        chain_code: [0; 32],
        public_key: [0; 33],
    };

    /// Parses and validates a base58check extended public key string.
    pub fn parse_str(input: &str) -> Result<Self, XpubError> {
        if input.len() > STRING_MAX {
            return Err(XpubError::WrongLength);
        }

        let mut decoded = [0u8; base58::MAX_DECODED];
        let len =
            base58::decode_check(input.as_bytes(), &mut decoded).map_err(XpubError::Base58)?;
        if len != RAW_LEN {
            return Err(XpubError::WrongLength);
        }

        Self::parse_raw(&decoded[..RAW_LEN])
    }

    fn parse_raw(raw: &[u8]) -> Result<Self, XpubError> {
        debug_assert_eq!(raw.len(), RAW_LEN);

        let version = u32::from_be_bytes([raw[0], raw[1], raw[2], raw[3]]);
        let (network, script) = VERSIONS
            .iter()
            .find(|(v, _, _)| *v == version)
            .map(|(_, network, script)| (*network, *script))
            .ok_or(XpubError::UnknownVersion)?;

        let depth = raw[4];
        let mut parent_fingerprint = [0u8; 4];
        parent_fingerprint.copy_from_slice(&raw[5..9]);
        let child_number = u32::from_be_bytes([raw[9], raw[10], raw[11], raw[12]]);

        // A depth-0 (master) key cannot have a parent or a child index.
        if depth == 0 && (parent_fingerprint != [0u8; 4] || child_number != 0) {
            return Err(XpubError::InvalidStructure);
        }

        let mut chain_code = [0u8; 32];
        chain_code.copy_from_slice(&raw[13..45]);
        let mut public_key = [0u8; 33];
        public_key.copy_from_slice(&raw[45..78]);

        // Reject keys whose point is not actually on the curve.
        decode_point(&public_key)?;

        Ok(Self {
            network,
            script,
            depth,
            parent_fingerprint,
            child_number,
            chain_code,
            public_key,
        })
    }

    /// First four bytes of hash160 of the serialized public key.
    pub fn fingerprint(&self) -> [u8; 4] {
        let hash = hashes::hash160(&self.public_key);
        [hash[0], hash[1], hash[2], hash[3]]
    }

    /// CKDpub: derives the non-hardened child key at `index`.
    pub fn derive_child(&self, index: u32) -> Result<Self, XpubError> {
        if index >= 0x8000_0000 {
            return Err(XpubError::HardenedChild);
        }
        if self.depth == u8::MAX {
            return Err(XpubError::DepthExhausted);
        }

        let i = hashes::hmac_sha512(
            &self.chain_code,
            &[&self.public_key, &index.to_be_bytes()],
        );
        let (il, ir) = i.split_at(32);

        // BIP32 marks the derivation invalid when parse256(IL) >= n;
        // from_repr performs exactly that range check.
        let tweak = Option::<Scalar>::from(Scalar::from_repr(FieldBytes::clone_from_slice(il)))
            .ok_or(XpubError::InvalidChildKey)?;

        let parent_point = decode_point(&self.public_key)?;
        let child_point = ProjectivePoint::GENERATOR * tweak + parent_point;
        if bool::from(child_point.is_identity()) {
            return Err(XpubError::InvalidChildKey);
        }

        let encoded = child_point.to_affine().to_encoded_point(true);
        let mut public_key = [0u8; 33];
        public_key.copy_from_slice(encoded.as_bytes());

        let mut chain_code = [0u8; 32];
        chain_code.copy_from_slice(ir);

        Ok(Self {
            network: self.network,
            script: self.script,
            depth: self.depth + 1,
            parent_fingerprint: self.fingerprint(),
            child_number: index,
            chain_code,
            public_key,
        })
    }
}

fn decode_point(bytes: &[u8; 33]) -> Result<ProjectivePoint, XpubError> {
    if bytes[0] != 0x02 && bytes[0] != 0x03 {
        return Err(XpubError::InvalidPublicKey);
    }
    let encoded = EncodedPoint::from_bytes(bytes).map_err(|_| XpubError::InvalidPublicKey)?;
    let affine = Option::<AffinePoint>::from(AffinePoint::from_encoded_point(&encoded))
        .ok_or(XpubError::InvalidPublicKey)?;
    Ok(ProjectivePoint::from(affine))
}

#[cfg(test)]
mod tests {
    use super::{ExtendedPubKey, Network, ScriptKind, XpubError};

    // BIP32 test vector 1 extended public keys, verbatim from the BIP text.
    const TV1_M: &str = "xpub661MyMwAqRbcFtXgS5sYJABqqG9YLmC4Q1Rdap9gSE8NqtwybGhePY2gZ29ESFjqJoCu1Rupje8YtGqsefD265TMg7usUDFdp6W1EGMcet8";
    const TV1_M_0H: &str = "xpub68Gmy5EdvgibQVfPdqkBBCHxA5htiqg55crXYuXoQRKfDBFA1WEjWgP6LHhwBZeNK1VTsfTFUHCdrfp1bgwQ9xv5ski8PX9rL2dZXvgGDnw";
    const TV1_M_0H_1: &str = "xpub6ASuArnXKPbfEwhqN6e3mwBcDTgzisQN1wXN9BJcM47sSikHjJf3UFHKkNAWbWMiGj7Wf5uMash7SyYq527Hqck2AxYysAA7xmALppuCkwQ";
    const TV1_M_0H_1_2H: &str = "xpub6D4BDPcP2GT577Vvch3R8wDkScZWzQzMMUm3PWbmWvVJrZwQY4VUNgqFJPMM3No2dFDFGTsxxpG5uJh7n7epu4trkrX7x7DogT5Uv6fcLW5";
    const TV1_M_0H_1_2H_2: &str = "xpub6FHa3pjLCk84BayeJxFW2SP4XRrFd1JYnxeLeU8EqN3vDfZmbqBqaGJAyiLjTAwm6ZLRQUMv1ZACTj37sR62cfN7fe5JnJ7dh8zL4fiyLHV";
    const TV1_M_0H_1_2H_2_1G: &str = "xpub6H1LXWLaKsWFhvm6RVpEL9P4KfRZSW7abD2ttkWP3SSQvnyA8FSVqNTEcYFgJS2UaFcxupHiYkro49S8yGasTvXEYBVPamhGW6cFJodrTHy";

    // BIP84 account zpub (m/84'/0'/0' for the standard test mnemonic).
    const BIP84_ACCOUNT_ZPUB: &str = "zpub6rFR7y4Q2AijBEqTUquhVz398htDFrtymD9xYYfG1m4wAcvPhXNfE3EfH1r1ADqtfSdVCToUG868RvUUkgDKf31mGDtKsAYz2oz2AGutZYs";

    // BIP84 account *private* key. Must always be rejected.
    const BIP84_ACCOUNT_ZPRV: &str = "zprvAdG4iTXWBoARxkkzNpNh8r6Qag3irQB8PzEMkAFeTRXxHpbF9z4QgEvBRmfvqWvGp42t42nvgGpNgYSJA9iefm1yYNZKEm7z6qUWCroSQnE";

    fn parse(s: &str) -> ExtendedPubKey {
        ExtendedPubKey::parse_str(s).expect("test vector xpub must parse")
    }

    fn assert_same_key(derived: &ExtendedPubKey, expected: &ExtendedPubKey) {
        assert_eq!(derived.public_key, expected.public_key);
        assert_eq!(derived.chain_code, expected.chain_code);
        assert_eq!(derived.depth, expected.depth);
        assert_eq!(derived.parent_fingerprint, expected.parent_fingerprint);
        assert_eq!(derived.child_number, expected.child_number);
    }

    #[test]
    fn parses_master_xpub_metadata() {
        let master = parse(TV1_M);
        assert_eq!(master.network, Network::Mainnet);
        assert_eq!(master.script, ScriptKind::Generic);
        assert_eq!(master.depth, 0);
        assert_eq!(master.parent_fingerprint, [0u8; 4]);
        assert_eq!(master.child_number, 0);
    }

    #[test]
    fn derives_bip32_vector1_public_children() {
        // m/0H -> m/0H/1
        let m_0h = parse(TV1_M_0H);
        assert_same_key(&m_0h.derive_child(1).unwrap(), &parse(TV1_M_0H_1));

        // m/0H/1/2H -> m/0H/1/2H/2 -> m/0H/1/2H/2/1000000000
        let m_0h_1_2h = parse(TV1_M_0H_1_2H);
        let step = m_0h_1_2h.derive_child(2).unwrap();
        assert_same_key(&step, &parse(TV1_M_0H_1_2H_2));
        assert_same_key(
            &step.derive_child(1_000_000_000).unwrap(),
            &parse(TV1_M_0H_1_2H_2_1G),
        );
    }

    #[test]
    fn derivation_is_deterministic() {
        let account = parse(BIP84_ACCOUNT_ZPUB);
        let first = account.derive_child(0).unwrap().derive_child(7).unwrap();
        let second = account.derive_child(0).unwrap().derive_child(7).unwrap();
        assert_eq!(first.public_key, second.public_key);
        assert_eq!(first.chain_code, second.chain_code);
    }

    #[test]
    fn recognizes_slip132_zpub_as_native_segwit_mainnet() {
        let account = parse(BIP84_ACCOUNT_ZPUB);
        assert_eq!(account.network, Network::Mainnet);
        assert_eq!(account.script, ScriptKind::P2wpkh);
        assert_eq!(account.depth, 3);
    }

    #[test]
    fn rejects_private_extended_keys() {
        assert_eq!(
            ExtendedPubKey::parse_str(BIP84_ACCOUNT_ZPRV),
            Err(XpubError::UnknownVersion)
        );
    }

    #[test]
    fn rejects_hardened_child_derivation() {
        let account = parse(BIP84_ACCOUNT_ZPUB);
        assert_eq!(
            account.derive_child(0x8000_0000),
            Err(XpubError::HardenedChild)
        );
    }

    #[test]
    fn rejects_oversized_input() {
        let long = [b'x'; super::STRING_MAX + 1];
        let as_str = core::str::from_utf8(&long).unwrap();
        assert_eq!(
            ExtendedPubKey::parse_str(as_str),
            Err(XpubError::WrongLength)
        );
    }
}
