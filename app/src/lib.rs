#![no_std]

pub mod address;
pub mod base58;
pub mod bech32;
pub mod bip32;
pub mod hashes;

use core::ffi::c_char;
use core::str;

pub const SCREEN_COUNT: usize = 3;
pub const SCREEN_LINE_COUNT: usize = 3;
pub const PREVIEW_LINE_WIDTH: usize = 21;
pub const PAYLOAD_LINE_WIDTH: usize = 21;
pub const PAYLOAD_MAX_LEN: usize = 96;
pub const PREVIEW_LINE_BUF: usize = PREVIEW_LINE_WIDTH + 1;
pub const PAYLOAD_LINE_BUF: usize = PAYLOAD_LINE_WIDTH + 1;
pub const PAYLOAD_BUF: usize = PAYLOAD_MAX_LEN + 1;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    FilePreview = 0,
    PayloadText = 1,
    PayloadQr = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadStatus {
    Ready,
    MissingFile,
    EmptyFile,
    PayloadTooLong,
    IoError,
    XpubInvalid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PayloadKind {
    Address,
    Bip21,
    Xpub,
    Descriptor,
    Unknown,
}

#[derive(Clone, Copy)]
pub struct FixedCString<const N: usize> {
    bytes: [u8; N],
    len: usize,
}

impl<const N: usize> FixedCString<N> {
    pub const fn new() -> Self {
        Self {
            bytes: [0; N],
            len: 0,
        }
    }

    pub fn clear(&mut self) {
        self.len = 0;
        self.bytes[0] = 0;
    }

    pub fn set_str(&mut self, value: &str) {
        self.set_bytes(value.as_bytes());
    }

    pub fn set_bytes(&mut self, value: &[u8]) {
        self.clear();

        let mut index = 0;
        while index < value.len() && index + 1 < N {
            let byte = value[index];
            self.bytes[index] = if byte.is_ascii_graphic() || byte == b' ' {
                byte
            } else {
                b'?'
            };
            index += 1;
        }

        self.len = index;
        self.bytes[self.len] = 0;
    }

    pub fn as_ptr(&self) -> *const c_char {
        self.bytes.as_ptr().cast()
    }

    pub fn as_str(&self) -> &str {
        str::from_utf8(&self.bytes[..self.len]).unwrap_or("")
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl<const N: usize> Default for FixedCString<N> {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy)]
pub struct TracerData {
    pub status: LoadStatus,
    pub payload_kind: PayloadKind,
    pub preview: [FixedCString<PREVIEW_LINE_BUF>; SCREEN_LINE_COUNT],
    pub payload: FixedCString<PAYLOAD_BUF>,
}

impl TracerData {
    pub const fn new() -> Self {
        Self {
            status: LoadStatus::MissingFile,
            payload_kind: PayloadKind::Unknown,
            preview: [FixedCString::new(); SCREEN_LINE_COUNT],
            payload: FixedCString::new(),
        }
    }

    pub fn missing_file() -> Self {
        let mut data = Self::new();
        data.status = LoadStatus::MissingFile;
        data.preview[0].set_str("Missing tracer.txt");
        data.preview[1].set_str("Put file in inbox");
        data.preview[2].set_str("Press OK reload");
        data
    }

    pub fn io_error() -> Self {
        let mut data = Self::new();
        data.status = LoadStatus::IoError;
        data.preview[0].set_str("Storage read failed");
        data.preview[1].set_str("Check SD card");
        data.preview[2].set_str("Press OK reload");
        data
    }

    pub fn from_bytes(bytes: &[u8]) -> Self {
        let mut data = Self::new();
        data.copy_preview_lines(bytes);

        let payload = first_non_empty_line(bytes);
        if payload.is_empty() {
            data.status = LoadStatus::EmptyFile;
            data.preview[0].set_str("Tracer file empty");
            data.preview[1].set_str("Add payload on line1");
            data.preview[2].set_str("Press OK reload");
            return data;
        }

        let trimmed = trim_ascii(payload);
        data.payload_kind = classify_payload(trimmed);
        data.payload.set_bytes(trimmed);

        data.status = if trimmed.len() > PAYLOAD_MAX_LEN {
            LoadStatus::PayloadTooLong
        } else {
            LoadStatus::Ready
        };

        if data.status == LoadStatus::PayloadTooLong {
            data.preview[0].set_str("Payload too long");
            data.preview[1].set_str("Shorten first line");
            data.preview[2].set_str("Or use text view");
        }

        data
    }

        /// When the loaded payload is an extended public key, derives the first
    /// BIP84 receive address (chain 0, index 0) and makes it the payload.
    /// Exercises parse -> CKDpub -> hash160 -> bech32 on real hardware.
    pub fn apply_xpub_derivation(&mut self) {
        if self.status != LoadStatus::Ready || self.payload_kind != PayloadKind::Xpub {
            return;
        }

        match bip32::ExtendedPubKey::parse_str(self.payload.as_str())
            .and_then(|account| account.derive_child(0))
            .and_then(|external| external.derive_child(0))
        {
            Ok(child) => {
                let derived = address::p2wpkh(&child.public_key, child.network);
                self.payload.set_str(derived.as_str());
                self.payload_kind = PayloadKind::Address;
            }
            Err(_) => {
                self.status = LoadStatus::XpubInvalid;
                self.preview[0].set_str("Xpub rejected");
                self.preview[1].set_str("Bad key or checksum");
                self.preview[2].set_str("Check import file");
            }
        }
    }

    pub fn fill_payload_lines(
        &self,
        lines: &mut [FixedCString<PAYLOAD_LINE_BUF>; SCREEN_LINE_COUNT],
    ) {
        let payload = self.payload.as_str().as_bytes();

        for line in lines.iter_mut() {
            line.clear();
        }

        for (index, chunk) in payload.chunks(PAYLOAD_LINE_WIDTH).take(SCREEN_LINE_COUNT).enumerate() {
            lines[index].set_bytes(chunk);
        }
    }

    fn copy_preview_lines(&mut self, bytes: &[u8]) {
        for line in self.preview.iter_mut() {
            line.clear();
        }

        for (index, line) in bytes
            .split(|byte| *byte == b'\n')
            .map(trim_trailing_cr)
            .take(SCREEN_LINE_COUNT)
            .enumerate()
        {
            self.preview[index].set_bytes(line);
        }
    }
}

impl Default for TracerData {
    fn default() -> Self {
        Self::new()
    }
}

impl Screen {
    pub fn next(self) -> Self {
        match self {
            Self::FilePreview => Self::PayloadText,
            Self::PayloadText => Self::PayloadQr,
            Self::PayloadQr => Self::FilePreview,
        }
    }

    pub fn previous(self) -> Self {
        match self {
            Self::FilePreview => Self::PayloadQr,
            Self::PayloadText => Self::FilePreview,
            Self::PayloadQr => Self::PayloadText,
        }
    }

    pub fn from_u8(value: u8) -> Self {
        match value {
            0 => Self::FilePreview,
            1 => Self::PayloadText,
            2 => Self::PayloadQr,
            _ => Self::FilePreview,
        }
    }

    pub fn as_u8(self) -> u8 {
        self as u8
    }

    pub fn index(self) -> usize {
        self as usize
    }
}

pub fn classify_payload(payload: &[u8]) -> PayloadKind {
    if payload.is_empty() {
        return PayloadKind::Unknown;
    }

    if payload.starts_with(b"bitcoin:") {
        return PayloadKind::Bip21;
    }

    if payload.starts_with(b"xpub")
        || payload.starts_with(b"ypub")
        || payload.starts_with(b"zpub")
        || payload.starts_with(b"tpub")
        || payload.starts_with(b"upub")
        || payload.starts_with(b"vpub")
    {
        return PayloadKind::Xpub;
    }

    if payload.starts_with(b"addr(")
        || payload.starts_with(b"wpkh(")
        || payload.starts_with(b"pkh(")
        || payload.starts_with(b"tr(")
        || payload.contains(&b'[')
    {
        return PayloadKind::Descriptor;
    }

    if payload.iter().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'1'..=b'9')) {
        return PayloadKind::Address;
    }

    PayloadKind::Unknown
}

fn first_non_empty_line(bytes: &[u8]) -> &[u8] {
    for line in bytes.split(|byte| *byte == b'\n') {
        let trimmed = trim_ascii(trim_trailing_cr(line));
        if !trimmed.is_empty() {
            return trimmed;
        }
    }

    &[]
}

fn trim_trailing_cr(bytes: &[u8]) -> &[u8] {
    match bytes.last() {
        Some(b'\r') => &bytes[..bytes.len() - 1],
        _ => bytes,
    }
}

fn trim_ascii(bytes: &[u8]) -> &[u8] {
    let mut start = 0;
    let mut end = bytes.len();

    while start < end && bytes[start].is_ascii_whitespace() {
        start += 1;
    }

    while end > start && bytes[end - 1].is_ascii_whitespace() {
        end -= 1;
    }

    &bytes[start..end]
}

#[cfg(test)]
mod tests {
    use super::{
        LoadStatus, PayloadKind, Screen, TracerData, PAYLOAD_LINE_WIDTH, SCREEN_COUNT,
    };

    #[test]
    fn next_wraps_between_tracer_screens() {
        assert_eq!(Screen::FilePreview.next(), Screen::PayloadText);
        assert_eq!(Screen::PayloadText.next(), Screen::PayloadQr);
        assert_eq!(Screen::PayloadQr.next(), Screen::FilePreview);
    }

    #[test]
    fn previous_wraps_between_tracer_screens() {
        assert_eq!(Screen::FilePreview.previous(), Screen::PayloadQr);
        assert_eq!(Screen::PayloadText.previous(), Screen::FilePreview);
        assert_eq!(Screen::PayloadQr.previous(), Screen::PayloadText);
    }

    #[test]
    fn classifies_common_payload_types() {
        assert_eq!(super::classify_payload(b"bitcoin:bc1qtest"), PayloadKind::Bip21);
        assert_eq!(super::classify_payload(b"xpub123"), PayloadKind::Xpub);
        assert_eq!(super::classify_payload(b"wpkh([abcd]xpub/0/*)"), PayloadKind::Descriptor);
        assert_eq!(
            super::classify_payload(b"bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4"),
            PayloadKind::Address
        );
    }

    #[test]
    fn tracer_loads_preview_and_payload_from_file_bytes() {
        let data = TracerData::from_bytes(
            b"bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4\nlabel=phase2\nnotes=demo\n",
        );

        assert_eq!(data.status, LoadStatus::Ready);
        assert_eq!(data.payload_kind, PayloadKind::Address);
        assert_eq!(data.preview[0].as_str(), "bc1qw508d6qejxtdg4y5r");
        assert_eq!(data.preview[1].as_str(), "label=phase2");
        assert_eq!(data.payload.as_str(), "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4");
    }

    #[test]
    fn empty_files_report_actionable_error() {
        let data = TracerData::from_bytes(b"\n  \r\n");

        assert_eq!(data.status, LoadStatus::EmptyFile);
        assert_eq!(data.preview[0].as_str(), "Tracer file empty");
        assert!(data.payload.as_str().is_empty());
    }

    #[test]
    fn long_payloads_are_kept_for_text_view_but_marked_unready() {
        let long_payload = b"xpub661MyMwAqRbcF1a2b3c4d5e6f7g8h9i0j1k2l3m4n5o6p7q8r9s0t1u2v3w4x5y6z7aaabbbcccdddeeefffggghhhiiijjjkkklllmmm";
        let data = TracerData::from_bytes(long_payload);
        let mut lines = [Default::default(), Default::default(), Default::default()];

        data.fill_payload_lines(&mut lines);

        assert_eq!(data.status, LoadStatus::PayloadTooLong);
        assert_eq!(data.payload_kind, PayloadKind::Xpub);
        assert_eq!(lines[0].as_str().len(), PAYLOAD_LINE_WIDTH);
        assert_eq!(SCREEN_COUNT, 3);
    }
}
