//! Bitcoin Receive Only library: all logic that does not require Flipper
//! hardware. Everything in here is host-testable; the binary in main.rs is
//! a thin device layer over these modules.

#![no_std]

pub mod address;
pub mod base58;
pub mod bech32;
pub mod bip32;
pub mod hashes;
pub mod wallet;

use core::ffi::c_char;
use core::str;

/// A fixed-capacity NUL-terminated string for direct use with canvas FFI.
/// Bytes outside printable ASCII are replaced with '?'; oversized input is
/// truncated.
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

impl<const N: usize> PartialEq for FixedCString<N> {
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}

impl<const N: usize> Eq for FixedCString<N> {}

impl<const N: usize> core::fmt::Debug for FixedCString<N> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Debug::fmt(self.as_str(), f)
    }
}

/// Appends bytes and formatted numbers into a fixed buffer, tracking
/// overflow instead of panicking. Used for display lines and file output.
pub struct ByteWriter<'a> {
    buf: &'a mut [u8],
    len: usize,
    overflow: bool,
}

impl<'a> ByteWriter<'a> {
    pub fn new(buf: &'a mut [u8]) -> Self {
        Self {
            buf,
            len: 0,
            overflow: false,
        }
    }

    pub fn push(&mut self, bytes: &[u8]) {
        let space = self.buf.len() - self.len;
        if bytes.len() > space {
            self.overflow = true;
            return;
        }
        self.buf[self.len..self.len + bytes.len()].copy_from_slice(bytes);
        self.len += bytes.len();
    }

    pub fn push_u32(&mut self, value: u32) {
        let mut digits = [0u8; 10];
        let len = fmt_u32(value, &mut digits);
        self.push(&digits[..len]);
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn overflowed(&self) -> bool {
        self.overflow
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.buf[..self.len]
    }
}

/// Writes `value` as decimal digits, returning the digit count.
pub fn fmt_u32(value: u32, out: &mut [u8; 10]) -> usize {
    let mut digits = [0u8; 10];
    let mut count = 0;
    let mut remaining = value;
    loop {
        digits[count] = b'0' + (remaining % 10) as u8;
        remaining /= 10;
        count += 1;
        if remaining == 0 {
            break;
        }
    }
    for index in 0..count {
        out[index] = digits[count - 1 - index];
    }
    count
}

/// Parses an unsigned decimal integer; rejects empty input and overflow.
pub fn parse_u32(bytes: &[u8]) -> Option<u32> {
    if bytes.is_empty() || bytes.len() > 10 {
        return None;
    }
    let mut value: u32 = 0;
    for &byte in bytes {
        if !byte.is_ascii_digit() {
            return None;
        }
        value = value
            .checked_mul(10)?
            .checked_add(u32::from(byte - b'0'))?;
    }
    Some(value)
}

pub(crate) fn trim_trailing_cr(bytes: &[u8]) -> &[u8] {
    match bytes.last() {
        Some(b'\r') => &bytes[..bytes.len() - 1],
        _ => bytes,
    }
}

pub(crate) fn trim_ascii(bytes: &[u8]) -> &[u8] {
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
    use super::{fmt_u32, parse_u32, ByteWriter, FixedCString};

    #[test]
    fn formats_and_parses_u32_boundaries() {
        fn fmt(value: u32) -> ([u8; 10], usize) {
            let mut buf = [0u8; 10];
            let len = fmt_u32(value, &mut buf);
            (buf, len)
        }
        let (buf, len) = fmt(0);
        assert_eq!(&buf[..len], b"0");
        let (buf, len) = fmt(999_999);
        assert_eq!(&buf[..len], b"999999");
        let (buf, len) = fmt(u32::MAX);
        assert_eq!(&buf[..len], b"4294967295");

        assert_eq!(parse_u32(b"0"), Some(0));
        assert_eq!(parse_u32(b"4294967295"), Some(u32::MAX));
        assert_eq!(parse_u32(b"4294967296"), None);
        assert_eq!(parse_u32(b""), None);
        assert_eq!(parse_u32(b"12a"), None);
    }

    #[test]
    fn byte_writer_tracks_overflow_without_partial_writes() {
        let mut buf = [0u8; 8];
        let mut writer = ByteWriter::new(&mut buf);
        writer.push(b"12345");
        assert!(!writer.overflowed());
        writer.push(b"6789");
        assert!(writer.overflowed());
        assert_eq!(writer.as_slice(), b"12345");
    }

    #[test]
    fn fixed_cstring_sanitizes_and_truncates() {
        let mut s: FixedCString<6> = FixedCString::new();
        s.set_bytes(b"ab\x01cdEXTRA");
        assert_eq!(s.as_str(), "ab?cd");
    }
}
