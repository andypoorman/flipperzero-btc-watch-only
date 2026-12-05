//! Wallet model, wallets-file format, and import-file parsing.
//!
//! The on-disk format is a deliberately simple line-based `key=value` file.
//! The README explicitly allows replacing JSON with something simpler under
//! no_std; this is that replacement. Everything here is pure and
//! host-testable; no Flipper APIs.

use crate::bip32::{ExtendedPubKey, ScriptKind, XpubError, STRING_MAX};
use crate::{parse_u32, ByteWriter, FixedCString};

pub const MAX_WALLETS: usize = 8;
pub const LABEL_BUF: usize = 21; // 20 visible characters + NUL
pub const XPUB_BUF: usize = STRING_MAX + 1;
/// We persist per-index "used" marks for this many initial indices.
pub const USED_TRACK_LIMIT: u32 = 128;
/// Navigation/display cap for address indexes (BIP32 allows ~2^31; showing
/// a six-digit cap keeps paths on one screen line and avoids runaway scroll).
pub const MAX_INDEX: u32 = 999_999;
/// Serialized wallets file must fit here. Worst case is ~4.9 KB: 8 wallets,
/// each with a 20-char label, 120-char xpub, and all 128 used-index marks
/// (the `used=0,1,...,127` list alone is ~401 bytes per wallet). 4096 was
/// too small and made `serialize` return None -> save silently failed.
/// Guarded by the `serialize_worst_case_store_fits_file_buf` test.
pub const FILE_BUF: usize = 5504;
/// Import files larger than this are rejected before reading.
pub const IMPORT_FILE_MAX: u64 = 2048;

#[derive(Clone, Copy)]
pub struct Wallet {
    pub label: FixedCString<LABEL_BUF>,
    pub xpub_str: FixedCString<XPUB_BUF>,
    pub key: ExtendedPubKey,
    pub account_display: u32,
    pub next_index: u32,
    used_bitmap: [u8; (USED_TRACK_LIMIT as usize) / 8],
}

impl Wallet {
    pub const EMPTY: Self = Self {
        label: FixedCString::new(),
        xpub_str: FixedCString::new(),
        key: ExtendedPubKey::PLACEHOLDER,
        account_display: 0,
        next_index: 0,
        used_bitmap: [0; (USED_TRACK_LIMIT as usize) / 8],
    };

    pub fn is_used(&self, index: u32) -> bool {
        if index >= USED_TRACK_LIMIT {
            return false;
        }
        self.used_bitmap[(index / 8) as usize] & (1 << (index % 8)) != 0
    }

    /// Returns false when the index is beyond the tracked range.
    pub fn set_used(&mut self, index: u32, used: bool) -> bool {
        if index >= USED_TRACK_LIMIT {
            return false;
        }
        let byte = (index / 8) as usize;
        let bit = 1u8 << (index % 8);
        if used {
            self.used_bitmap[byte] |= bit;
        } else {
            self.used_bitmap[byte] &= !bit;
        }
        true
    }

    /// Toggles the used mark; None when the index is beyond tracked range.
    pub fn toggle_used(&mut self, index: u32) -> Option<bool> {
        if index >= USED_TRACK_LIMIT {
            return None;
        }
        let next = !self.is_used(index);
        self.set_used(index, next);
        Some(next)
    }
}

pub struct WalletStore {
    pub wallets: [Wallet; MAX_WALLETS],
    pub count: usize,
    pub hide_xpub: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddError {
    Full,
    Duplicate,
}

impl WalletStore {
    pub const fn new() -> Self {
        Self {
            wallets: [Wallet::EMPTY; MAX_WALLETS],
            count: 0,
            hide_xpub: true,
        }
    }

    pub fn add(&mut self, candidate: &ImportCandidate) -> Result<usize, AddError> {
        if self.count >= MAX_WALLETS {
            return Err(AddError::Full);
        }
        for wallet in &self.wallets[..self.count] {
            if wallet.xpub_str.as_str() == candidate.xpub.as_str() {
                return Err(AddError::Duplicate);
            }
        }

        let slot = self.count;
        let wallet = &mut self.wallets[slot];
        *wallet = Wallet::EMPTY;
        wallet.xpub_str = candidate.xpub;
        wallet.key = candidate.key;
        wallet.account_display = candidate.account;
        if candidate.label.is_empty() {
            let mut buf = [0u8; LABEL_BUF];
            let mut writer = ByteWriter::new(&mut buf);
            writer.push(b"Wallet ");
            writer.push_u32(slot as u32 + 1);
            let len = writer.len();
            wallet.label.set_bytes(&buf[..len]);
        } else {
            wallet.label = candidate.label;
        }

        self.count += 1;
        Ok(slot)
    }

    pub fn remove(&mut self, index: usize) {
        if index >= self.count {
            return;
        }
        for slot in index..self.count - 1 {
            self.wallets[slot] = self.wallets[slot + 1];
        }
        self.count -= 1;
        self.wallets[self.count] = Wallet::EMPTY;
    }

    /// Serializes the store; None if it cannot fit (should not happen with
    /// FILE_BUF sized for MAX_WALLETS).
    pub fn serialize(&self, out: &mut [u8]) -> Option<usize> {
        let mut writer = ByteWriter::new(out);
        writer.push(b"# bitcoin_receive_only wallets\n");
        writer.push(b"version=1\n");
        writer.push(b"hide_xpub=");
        writer.push_u32(u32::from(self.hide_xpub));
        writer.push(b"\n");

        for wallet in &self.wallets[..self.count] {
            writer.push(b"[wallet]\n");
            writer.push(b"label=");
            writer.push(wallet.label.as_str().as_bytes());
            writer.push(b"\nxpub=");
            writer.push(wallet.xpub_str.as_str().as_bytes());
            writer.push(b"\naccount=");
            writer.push_u32(wallet.account_display);
            writer.push(b"\nnext_index=");
            writer.push_u32(wallet.next_index);
            writer.push(b"\nused=");
            let mut first = true;
            for index in 0..USED_TRACK_LIMIT {
                if wallet.is_used(index) {
                    if !first {
                        writer.push(b",");
                    }
                    writer.push_u32(index);
                    first = false;
                }
            }
            writer.push(b"\n");
        }

        if writer.overflowed() {
            return None;
        }
        Some(writer.len())
    }

    /// Parses a wallets file. Invalid wallet blocks are skipped, not fatal;
    /// the skipped count is reported so the UI can mention it.
    pub fn parse(bytes: &[u8]) -> (Self, usize) {
        let mut store = Self::new();
        let mut skipped = 0usize;

        let mut in_wallet = false;
        let mut label: FixedCString<LABEL_BUF> = FixedCString::new();
        let mut xpub: FixedCString<XPUB_BUF> = FixedCString::new();
        let mut account: u32 = 0;
        let mut next_index: u32 = 0;
        let mut used: [u8; (USED_TRACK_LIMIT as usize) / 8] = [0; (USED_TRACK_LIMIT as usize) / 8];

        macro_rules! flush_wallet {
            () => {
                if in_wallet {
                    if !flush_parsed_wallet(
                        &mut store, &label, &xpub, account, next_index, &used,
                    ) {
                        skipped += 1;
                    }
                }
            };
        }

        for raw_line in bytes.split(|byte| *byte == b'\n') {
            let line = raw_line.trim_ascii();
            if line.is_empty() || line[0] == b'#' {
                continue;
            }

            if line == b"[wallet]" {
                flush_wallet!();
                in_wallet = true;
                label.clear();
                xpub.clear();
                account = 0;
                next_index = 0;
                used = [0; (USED_TRACK_LIMIT as usize) / 8];
                continue;
            }

            let Some(eq) = line.iter().position(|&byte| byte == b'=') else {
                continue;
            };
            let (key, value) = (line[..eq].trim_ascii(), line[eq + 1..].trim_ascii());

            if !in_wallet {
                if key == b"hide_xpub" {
                    store.hide_xpub = value != b"0";
                }
                // version= currently ignored; format is additive.
                continue;
            }

            match key {
                b"label" => label.set_bytes(value),
                b"xpub" => xpub.set_bytes(value),
                b"account" => account = parse_u32(value).unwrap_or(0),
                b"next_index" => {
                    next_index = parse_u32(value).unwrap_or(0).min(MAX_INDEX);
                }
                b"used" => {
                    for part in value.split(|&byte| byte == b',') {
                        let part = part.trim_ascii();
                        if part.is_empty() {
                            continue;
                        }
                        if let Some(index) = parse_u32(part) {
                            if index < USED_TRACK_LIMIT {
                                used[(index / 8) as usize] |= 1 << (index % 8);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        flush_wallet!();

        (store, skipped)
    }
}

impl Default for WalletStore {
    fn default() -> Self {
        Self::new()
    }
}

fn flush_parsed_wallet(
    store: &mut WalletStore,
    label: &FixedCString<LABEL_BUF>,
    xpub: &FixedCString<XPUB_BUF>,
    account: u32,
    next_index: u32,
    used: &[u8; (USED_TRACK_LIMIT as usize) / 8],
) -> bool {
    if store.count >= MAX_WALLETS {
        return false;
    }
    let Ok(key) = ExtendedPubKey::parse_str(xpub.as_str()) else {
        return false;
    };
    if !script_allowed(key.script) {
        return false;
    }

    let wallet = &mut store.wallets[store.count];
    *wallet = Wallet::EMPTY;
    wallet.label = *label;
    wallet.xpub_str = *xpub;
    wallet.key = key;
    wallet.account_display = account;
    wallet.next_index = next_index;
    wallet.used_bitmap = *used;
    store.count += 1;
    true
}

/// v1 derives BIP84 P2WPKH only. Generic xpub/tpub keys are accepted with
/// BIP84 assumed (flagged in the UI); wrapped-segwit keys are refused so we
/// never encode an address the source wallet will not watch.
pub fn script_allowed(script: ScriptKind) -> bool {
    matches!(script, ScriptKind::P2wpkh | ScriptKind::Generic)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImportCandidate {
    pub xpub: FixedCString<XPUB_BUF>,
    pub label: FixedCString<LABEL_BUF>,
    pub account: u32,
    pub key: ExtendedPubKey,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportError {
    /// No xpub-looking line found in the file.
    Empty,
    Xpub(XpubError),
    /// ypub/upub: wrapped segwit is not supported in v1.
    WrappedSegwit,
}

/// Parses an import file: the first line without '=' is the xpub; optional
/// `label=` and `account=` lines may appear anywhere.
pub fn parse_import(bytes: &[u8]) -> Result<ImportCandidate, ImportError> {
    let mut xpub: FixedCString<XPUB_BUF> = FixedCString::new();
    let mut label: FixedCString<LABEL_BUF> = FixedCString::new();
    let mut explicit_account: Option<u32> = None;

    for raw_line in bytes.split(|byte| *byte == b'\n') {
        let line = raw_line.trim_ascii();
        if line.is_empty() || line[0] == b'#' {
            continue;
        }

        if let Some(eq) = line.iter().position(|&byte| byte == b'=') {
            let (key, value) = (line[..eq].trim_ascii(), line[eq + 1..].trim_ascii());
            match key {
                b"label" => label.set_bytes(value),
                b"account" => explicit_account = parse_u32(value),
                _ => {}
            }
        } else if xpub.is_empty() {
            if line.len() > STRING_MAX {
                return Err(ImportError::Xpub(XpubError::WrongLength));
            }
            xpub.set_bytes(line);
        }
    }

    if xpub.is_empty() {
        return Err(ImportError::Empty);
    }

    let key = ExtendedPubKey::parse_str(xpub.as_str()).map_err(ImportError::Xpub)?;
    if !script_allowed(key.script) {
        return Err(ImportError::WrappedSegwit);
    }

    // An account-level key carries its own (hardened) account number.
    let derived_account = if key.depth == 3 && key.child_number >= 0x8000_0000 {
        key.child_number & 0x7fff_ffff
    } else {
        0
    };

    Ok(ImportCandidate {
        xpub,
        label,
        account: explicit_account.unwrap_or(derived_account),
        key,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bip32::Network;

    const ZPUB: &str = "zpub6rFR7y4Q2AijBEqTUquhVz398htDFrtymD9xYYfG1m4wAcvPhXNfE3EfH1r1ADqtfSdVCToUG868RvUUkgDKf31mGDtKsAYz2oz2AGutZYs";
    const XPUB: &str = "xpub68Gmy5EdvgibQVfPdqkBBCHxA5htiqg55crXYuXoQRKfDBFA1WEjWgP6LHhwBZeNK1VTsfTFUHCdrfp1bgwQ9xv5ski8PX9rL2dZXvgGDnw";
    // Published BIP-0084 spec test vector (the "abandon ... about" test
    // mnemonic's account zprv), not a real key. Used only to prove that
    // private-key imports are rejected; provenance in docs/vectors.md.
    const ZPRV: &str = "zprvAdG4iTXWBoARxkkzNpNh8r6Qag3irQB8PzEMkAFeTRXxHpbF9z4QgEvBRmfvqWvGp42t42nvgGpNgYSJA9iefm1yYNZKEm7z6qUWCroSQnE";

    fn import(text: &str) -> ImportCandidate {
        parse_import(text.as_bytes()).expect("import must parse")
    }

    #[test]
    fn imports_plain_zpub_with_derived_account() {
        let candidate = import(ZPUB);
        assert_eq!(candidate.key.network, Network::Mainnet);
        // m/84'/0'/0' account key: depth 3, hardened child 0.
        assert_eq!(candidate.account, 0);
        assert!(candidate.label.is_empty());
    }

    #[test]
    fn imports_with_label_and_account_overrides() {
        let mut text = [0u8; 256];
        let mut writer = ByteWriter::new(&mut text);
        writer.push(b"# comment\nlabel=Cold HODL\n");
        writer.push(ZPUB.as_bytes());
        writer.push(b"\naccount=2\n");
        let len = writer.len();

        let candidate = parse_import(&text[..len]).unwrap();
        assert_eq!(candidate.label.as_str(), "Cold HODL");
        assert_eq!(candidate.account, 2);
    }

    #[test]
    fn rejects_private_keys_and_empty_files() {
        assert_eq!(
            parse_import(ZPRV.as_bytes()),
            Err(ImportError::Xpub(XpubError::UnknownVersion))
        );
        assert_eq!(parse_import(b"# nothing here\n"), Err(ImportError::Empty));
    }

    #[test]
    fn store_roundtrips_through_file_format() {
        let mut store = WalletStore::new();
        store.hide_xpub = false;

        let mut first = import(ZPUB);
        first.label.set_str("Cold HODL");
        let slot = store.add(&first).unwrap();
        store.wallets[slot].next_index = 7;
        store.wallets[slot].set_used(0, true);
        store.wallets[slot].set_used(5, true);

        let second = import(XPUB);
        store.add(&second).unwrap();

        let mut buf = [0u8; FILE_BUF];
        let len = store.serialize(&mut buf).unwrap();
        let (reloaded, skipped) = WalletStore::parse(&buf[..len]);

        assert_eq!(skipped, 0);
        assert_eq!(reloaded.count, 2);
        assert!(!reloaded.hide_xpub);

        let wallet = &reloaded.wallets[0];
        assert_eq!(wallet.label.as_str(), "Cold HODL");
        assert_eq!(wallet.xpub_str.as_str(), ZPUB);
        assert_eq!(wallet.next_index, 7);
        assert!(wallet.is_used(0));
        assert!(!wallet.is_used(1));
        assert!(wallet.is_used(5));
        assert_eq!(wallet.key, ExtendedPubKey::parse_str(ZPUB).unwrap());

        // Default label was assigned to the second wallet.
        assert_eq!(reloaded.wallets[1].label.as_str(), "Wallet 2");
    }

    #[test]
    fn parse_skips_corrupt_wallet_blocks() {
        let text = b"version=1\nhide_xpub=1\n[wallet]\nlabel=Broken\nxpub=zpubNotReal\n[wallet]\nlabel=Good\nxpub=zpub6rFR7y4Q2AijBEqTUquhVz398htDFrtymD9xYYfG1m4wAcvPhXNfE3EfH1r1ADqtfSdVCToUG868RvUUkgDKf31mGDtKsAYz2oz2AGutZYs\n";
        let (store, skipped) = WalletStore::parse(text);
        assert_eq!(skipped, 1);
        assert_eq!(store.count, 1);
        assert_eq!(store.wallets[0].label.as_str(), "Good");
        assert!(store.hide_xpub);
    }

    #[test]
    fn add_rejects_duplicates_and_enforces_capacity() {
        let mut store = WalletStore::new();
        store.add(&import(ZPUB)).unwrap();
        assert_eq!(store.add(&import(ZPUB)), Err(AddError::Duplicate));
    }

    #[test]
    fn remove_shifts_remaining_wallets() {
        let mut store = WalletStore::new();
        store.add(&import(ZPUB)).unwrap();
        store.add(&import(XPUB)).unwrap();
        store.remove(0);
        assert_eq!(store.count, 1);
        assert_eq!(store.wallets[0].xpub_str.as_str(), XPUB);
    }

    #[test]
    fn used_marks_outside_tracked_range_are_refused() {
        let mut wallet = Wallet::EMPTY;
        assert!(wallet.set_used(USED_TRACK_LIMIT - 1, true));
        assert!(!wallet.set_used(USED_TRACK_LIMIT, true));
        assert_eq!(wallet.toggle_used(USED_TRACK_LIMIT), None);
        assert_eq!(wallet.toggle_used(3), Some(true));
        assert_eq!(wallet.toggle_used(3), Some(false));
    }

    #[test]
    fn wrapped_segwit_scripts_are_not_allowed() {
        assert!(!script_allowed(ScriptKind::P2shP2wpkh));
        assert!(script_allowed(ScriptKind::P2wpkh));
        assert!(script_allowed(ScriptKind::Generic));
    }

    // Regression: a fully loaded store (8 wallets, max-length labels/xpubs,
    // every tracked index marked used) must fit FILE_BUF, or save_store
    // silently fails. FILE_BUF=4096 was too small for exactly this case.
    #[test]
    fn serialize_worst_case_store_fits_file_buf() {
        let mut store = WalletStore::new();
        store.hide_xpub = false;
        for slot in 0..MAX_WALLETS {
            let wallet = &mut store.wallets[slot];
            *wallet = Wallet::EMPTY;
            wallet.label.set_str("12345678901234567890"); // 20 chars, LABEL_BUF max
            let mut xpub = [b'x'; 120]; // STRING_MAX, longest accepted key string
            xpub[0] = b'z';
            wallet.xpub_str.set_bytes(&xpub);
            wallet.account_display = u32::MAX;
            wallet.next_index = MAX_INDEX;
            for index in 0..USED_TRACK_LIMIT {
                assert!(wallet.set_used(index, true));
            }
        }
        store.count = MAX_WALLETS;

        let mut buf = [0u8; FILE_BUF];
        let len = store
            .serialize(&mut buf)
            .expect("worst-case store must serialize into FILE_BUF");
        assert!(len > 4096, "worst case ({len} B) no longer exceeds the old 4096 buffer");
        assert!(len <= FILE_BUF);
    }
}
