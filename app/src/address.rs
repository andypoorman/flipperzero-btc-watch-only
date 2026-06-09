//! Bitcoin address encoding from derived public keys.
//!
//! v1 produces P2WPKH (BIP84 native segwit) addresses only. Other script
//! kinds are rejected at import time rather than encoded incorrectly here.

use crate::bech32;
use crate::bip32::Network;
use crate::hashes;

pub const ADDRESS_LEN: usize = bech32::P2WPKH_ADDRESS_LEN;

/// A fixed-buffer encoded address.
#[derive(Clone, Copy)]
pub struct Address {
    bytes: [u8; ADDRESS_LEN],
}

impl Address {
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.bytes).unwrap_or("")
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }
}

/// Encodes a compressed public key as a P2WPKH address.
pub fn p2wpkh(public_key: &[u8; 33], network: Network) -> Address {
    let program = hashes::hash160(public_key);
    let hrp: &[u8; 2] = match network {
        Network::Mainnet => b"bc",
        Network::Testnet => b"tb",
    };

    let mut bytes = [0u8; ADDRESS_LEN];
    bech32::encode_p2wpkh(hrp, &program, &mut bytes);
    Address { bytes }
}

#[cfg(test)]
mod tests {
    use super::p2wpkh;
    use crate::bip32::{ExtendedPubKey, Network};

    // BIP84 test vectors, verbatim from the BIP text:
    // mnemonic "abandon ... about", account root m/84'/0'/0'.
    const ACCOUNT_ZPUB: &str = "zpub6rFR7y4Q2AijBEqTUquhVz398htDFrtymD9xYYfG1m4wAcvPhXNfE3EfH1r1ADqtfSdVCToUG868RvUUkgDKf31mGDtKsAYz2oz2AGutZYs";
    const RECEIVE_0: &str = "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu"; // m/84'/0'/0'/0/0
    const RECEIVE_1: &str = "bc1qnjg0jd8228aq7egyzacy8cys3knf9xvrerkf9g"; // m/84'/0'/0'/0/1
    const CHANGE_0: &str = "bc1q8c6fshw2dlwun7ekn9qwf37cu2rn755upcp6el"; // m/84'/0'/0'/1/0

    #[test]
    fn derives_bip84_reference_addresses_end_to_end() {
        let account = ExtendedPubKey::parse_str(ACCOUNT_ZPUB).unwrap();

        let external = account.derive_child(0).unwrap();
        let receive_0 = p2wpkh(
            &external.derive_child(0).unwrap().public_key,
            Network::Mainnet,
        );
        let receive_1 = p2wpkh(
            &external.derive_child(1).unwrap().public_key,
            Network::Mainnet,
        );
        assert_eq!(receive_0.as_str(), RECEIVE_0);
        assert_eq!(receive_1.as_str(), RECEIVE_1);

        let change = account.derive_child(1).unwrap();
        let change_0 = p2wpkh(
            &change.derive_child(0).unwrap().public_key,
            Network::Mainnet,
        );
        assert_eq!(change_0.as_str(), CHANGE_0);
    }
}
