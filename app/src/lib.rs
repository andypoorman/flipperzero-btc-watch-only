#![no_std]

use core::ffi::c_char;
use core::str;

pub const SCREEN_COUNT: usize = 3;
pub const SCREEN_LINE_COUNT: usize = 3;
pub const MENU_LINE_COUNT: usize = 4;
pub const MAX_WALLETS: usize = 8;
pub const MAX_INBOX_FILES: usize = 8;
pub const JSON_BUF: usize = 2048;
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PayloadKind {
    Address,
    Bip21,
    Xpub,
    Descriptor,
    Unknown,
}

impl PayloadKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Address => "address",
            Self::Bip21 => "bip21",
            Self::Xpub => "xpub",
            Self::Descriptor => "descriptor",
            Self::Unknown => "unknown",
        }
    }

    pub fn from_str(value: &str) -> Self {
        match value {
            "address" => Self::Address,
            "bip21" => Self::Bip21,
            "xpub" => Self::Xpub,
            "descriptor" => Self::Descriptor,
            _ => Self::Unknown,
        }
    }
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

    pub fn append_str(&mut self, value: &str) {
        let mut index = self.len;
        for byte in value.as_bytes().iter().copied() {
            if index + 1 >= N {
                break;
            }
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

    pub fn append_bytes(&mut self, value: &[u8]) {
        let mut index = self.len;
        for byte in value.iter().copied() {
            if index + 1 >= N {
                break;
            }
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppScreen {
    Home,
    Wallets,
    WalletDetail,
    Import,
    Settings,
    About,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppState {
    pub screen: AppScreen,
    pub home_selected: usize,
    pub wallets_selected: usize,
    pub import_selected: usize,
}

impl AppState {
    pub const fn new() -> Self {
        Self {
            screen: AppScreen::Home,
            home_selected: 0,
            wallets_selected: 0,
            import_selected: 0,
        }
    }

    pub fn move_up(&mut self, wallet_count: usize, import_count: usize) {
        match self.screen {
            AppScreen::Home => {
                self.home_selected = if self.home_selected == 0 {
                    HOME_ITEM_COUNT - 1
                } else {
                    self.home_selected - 1
                };
            }
            AppScreen::Wallets => {
                let count = wallet_count.max(1);
                self.wallets_selected = if self.wallets_selected == 0 {
                    count - 1
                } else {
                    self.wallets_selected - 1
                };
            }
            AppScreen::Import => {
                let count = import_count.max(1);
                self.import_selected = if self.import_selected == 0 {
                    count - 1
                } else {
                    self.import_selected - 1
                };
            }
            _ => {}
        }
    }

    pub fn move_down(&mut self, wallet_count: usize, import_count: usize) {
        match self.screen {
            AppScreen::Home => {
                self.home_selected = (self.home_selected + 1) % HOME_ITEM_COUNT;
            }
            AppScreen::Wallets => {
                let count = wallet_count.max(1);
                self.wallets_selected = (self.wallets_selected + 1) % count;
            }
            AppScreen::Import => {
                let count = import_count.max(1);
                self.import_selected = (self.import_selected + 1) % count;
            }
            _ => {}
        }
    }

    pub fn activate(&mut self) {
        self.screen = match self.screen {
            AppScreen::Home => match self.home_selected {
                0 => AppScreen::Wallets,
                1 => AppScreen::Import,
                2 => AppScreen::Settings,
                _ => AppScreen::About,
            },
            AppScreen::Wallets => AppScreen::WalletDetail,
            screen => screen,
        };
    }

    pub fn back(&mut self) -> bool {
        match self.screen {
            AppScreen::Home => true,
            AppScreen::Wallets => {
                self.screen = AppScreen::Home;
                false
            }
            AppScreen::WalletDetail => {
                self.screen = AppScreen::Wallets;
                false
            }
            AppScreen::Import | AppScreen::Settings | AppScreen::About => {
                self.screen = AppScreen::Home;
                false
            }
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

pub const HOME_ITEM_COUNT: usize = 4;
pub const HOME_ITEMS: [&str; HOME_ITEM_COUNT] = ["Wallets", "Import", "Settings", "About"];

#[derive(Clone, Copy)]
pub struct WalletRecord {
    pub label: FixedCString<PREVIEW_LINE_BUF>,
    pub source: FixedCString<PREVIEW_LINE_BUF>,
    pub payload: FixedCString<PAYLOAD_BUF>,
    pub payload_kind: PayloadKind,
    pub used: bool,
}

impl WalletRecord {
    pub const fn new() -> Self {
        Self {
            label: FixedCString::new(),
            source: FixedCString::new(),
            payload: FixedCString::new(),
            payload_kind: PayloadKind::Unknown,
            used: false,
        }
    }

    pub fn from_import(file_name: &str, file_bytes: &[u8]) -> Result<Self, ImportError> {
        let tracer = TracerData::from_bytes(file_bytes);
        if tracer.status != LoadStatus::Ready && tracer.status != LoadStatus::PayloadTooLong {
            return Err(match tracer.status {
                LoadStatus::MissingFile | LoadStatus::IoError => ImportError::Io,
                LoadStatus::EmptyFile => ImportError::Empty,
                LoadStatus::PayloadTooLong => ImportError::PayloadTooLong,
                LoadStatus::Ready => ImportError::Empty,
            });
        }

        let mut record = Self::new();
        record.label = label_from_file_name(file_name);
        record.source.set_str(file_name);
        record.payload = tracer.payload;
        record.payload_kind = tracer.payload_kind;
        Ok(record)
    }
}

impl Default for WalletRecord {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy)]
pub struct WalletStore {
    pub wallets: [WalletRecord; MAX_WALLETS],
    pub count: usize,
}

impl WalletStore {
    pub const fn new() -> Self {
        Self {
            wallets: [WalletRecord::new(); MAX_WALLETS],
            count: 0,
        }
    }

    pub fn push(&mut self, record: WalletRecord) -> Result<(), ImportError> {
        if self.count >= MAX_WALLETS {
            return Err(ImportError::StoreFull);
        }
        self.wallets[self.count] = record;
        self.count += 1;
        Ok(())
    }

    pub fn get(&self, index: usize) -> Option<&WalletRecord> {
        if index < self.count {
            Some(&self.wallets[index])
        } else {
            None
        }
    }

    pub fn get_mut(&mut self, index: usize) -> Option<&mut WalletRecord> {
        if index < self.count {
            Some(&mut self.wallets[index])
        } else {
            None
        }
    }

    pub fn clamp_selection(&self, selected: usize) -> usize {
        if self.count == 0 {
            0
        } else {
            selected.min(self.count - 1)
        }
    }
}

impl Default for WalletStore {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy)]
pub struct InboxEntry {
    pub name: FixedCString<PREVIEW_LINE_BUF>,
}

impl InboxEntry {
    pub const fn new() -> Self {
        Self {
            name: FixedCString::new(),
        }
    }
}

impl Default for InboxEntry {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy)]
pub struct InboxList {
    pub entries: [InboxEntry; MAX_INBOX_FILES],
    pub count: usize,
}

impl InboxList {
    pub const fn new() -> Self {
        Self {
            entries: [InboxEntry::new(); MAX_INBOX_FILES],
            count: 0,
        }
    }

    pub fn push_name(&mut self, name: &str) {
        if self.count >= MAX_INBOX_FILES {
            return;
        }
        self.entries[self.count].name.set_str(name);
        self.count += 1;
    }

    pub fn get(&self, index: usize) -> Option<&InboxEntry> {
        if index < self.count {
            Some(&self.entries[index])
        } else {
            None
        }
    }

    pub fn clamp_selection(&self, selected: usize) -> usize {
        if self.count == 0 {
            0
        } else {
            selected.min(self.count - 1)
        }
    }
}

impl Default for InboxList {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportError {
    Empty,
    PayloadTooLong,
    StoreFull,
    Io,
}

pub fn label_from_file_name(file_name: &str) -> FixedCString<PREVIEW_LINE_BUF> {
    let mut label = FixedCString::<PREVIEW_LINE_BUF>::new();
    let bytes = file_name.as_bytes();
    let stem = match bytes.iter().rposition(|byte| *byte == b'.') {
        Some(index) if index > 0 => &bytes[..index],
        _ => bytes,
    };

    for byte in stem.iter().copied() {
        let out = match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' => byte,
            b'-' | b'_' | b' ' => b' ',
            _ => continue,
        };
        label.append_bytes(&[out]);
    }

    if label.is_empty() {
        label.set_str("Imported entry");
    }

    label
}

pub fn serialize_wallets_json(store: &WalletStore) -> FixedCString<JSON_BUF> {
    let mut out = FixedCString::<JSON_BUF>::new();
    out.set_str("{\"version\":1,\"wallets\":[");
    for index in 0..store.count {
        if index > 0 {
            out.append_str(",");
        }
        let wallet = &store.wallets[index];
        out.append_str("{\"label\":\"");
        out.append_str(wallet.label.as_str());
        out.append_str("\",\"source\":\"");
        out.append_str(wallet.source.as_str());
        out.append_str("\",\"payload\":\"");
        out.append_str(wallet.payload.as_str());
        out.append_str("\",\"kind\":\"");
        out.append_str(wallet.payload_kind.as_str());
        out.append_str("\",\"used\":");
        out.append_str(if wallet.used { "true" } else { "false" });
        out.append_str("}");
    }
    out.append_str("]}");
    out
}

pub fn parse_wallets_json(bytes: &[u8]) -> WalletStore {
    let mut store = WalletStore::new();
    let text = match str::from_utf8(bytes) {
        Ok(text) => text,
        Err(_) => return store,
        };
    let mut rest = text;

    while let Some(start) = rest.find("{\"label\":\"") {
        rest = &rest[start + "{\"label\":\"".len()..];
        let Some((label, next)) = split_once(rest, "\",\"source\":\"") else { break };
        let Some((source, next)) = split_once(next, "\",\"payload\":\"") else { break };
        let Some((payload, next)) = split_once(next, "\",\"kind\":\"") else { break };
        let Some((kind, next)) = split_once(next, "\",\"used\":") else { break };
        let Some((used, next)) = split_once(next, "}") else { break };

        let mut record = WalletRecord::new();
        record.label.set_str(label);
        record.source.set_str(source);
        record.payload.set_str(payload);
        record.payload_kind = PayloadKind::from_str(kind);
        record.used = used.starts_with("true");
        let _ = store.push(record);
        rest = next;
    }

    store
}

fn split_once<'a>(input: &'a str, needle: &str) -> Option<(&'a str, &'a str)> {
    input.find(needle).map(|index| (&input[..index], &input[index + needle.len()..]))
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
        AppScreen, AppState, HOME_ITEM_COUNT, LoadStatus, PayloadKind, Screen, TracerData,
        WalletRecord, WalletStore, label_from_file_name, parse_wallets_json, serialize_wallets_json,
        PAYLOAD_LINE_WIDTH, SCREEN_COUNT,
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

    #[test]
    fn home_selection_wraps_in_both_directions() {
        let mut state = AppState::new();

        state.move_up(3, 1);
        assert_eq!(state.home_selected, HOME_ITEM_COUNT - 1);

        state.move_down(3, 1);
        assert_eq!(state.home_selected, 0);
    }

    #[test]
    fn home_navigation_reaches_all_phase_three_screens() {
        let mut state = AppState::new();

        state.activate();
        assert_eq!(state.screen, AppScreen::Wallets);

        state.back();
        state.move_down(3, 1);
        state.activate();
        assert_eq!(state.screen, AppScreen::Import);

        state.back();
        state.move_down(3, 1);
        state.activate();
        assert_eq!(state.screen, AppScreen::Settings);

        state.back();
        state.move_down(3, 1);
        state.activate();
        assert_eq!(state.screen, AppScreen::About);
    }

    #[test]
    fn wallet_list_wraps_and_opens_detail() {
        let mut state = AppState::new();
        state.activate();

        state.move_up(3, 1);
        assert_eq!(state.wallets_selected, 2);

        state.activate();
        assert_eq!(state.screen, AppScreen::WalletDetail);
    }

    #[test]
    fn back_navigation_returns_to_parents_and_exits_from_home() {
        let mut state = AppState::new();

        state.activate();
        state.activate();
        assert_eq!(state.screen, AppScreen::WalletDetail);

        assert!(!state.back());
        assert_eq!(state.screen, AppScreen::Wallets);

        assert!(!state.back());
        assert_eq!(state.screen, AppScreen::Home);

        assert!(state.back());
    }

    #[test]
    fn file_name_becomes_readable_label() {
        let label = label_from_file_name("cold_hodl.txt");
        assert_eq!(label.as_str(), "cold hodl");
    }

    #[test]
    fn wallets_json_round_trips_narrow_phase_four_schema() {
        let mut store = WalletStore::new();
        let mut record = WalletRecord::new();
        record.label.set_str("Cold HODL");
        record.source.set_str("cold_hodl.txt");
        record.payload.set_str("bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4");
        record.payload_kind = PayloadKind::Address;
        record.used = true;
        store.push(record).unwrap();

        let json = serialize_wallets_json(&store);
        let parsed = parse_wallets_json(json.as_str().as_bytes());

        assert_eq!(parsed.count, 1);
        assert_eq!(parsed.wallets[0].label.as_str(), "Cold HODL");
        assert_eq!(parsed.wallets[0].source.as_str(), "cold_hodl.txt");
        assert_eq!(parsed.wallets[0].payload_kind, PayloadKind::Address);
        assert!(parsed.wallets[0].used);
    }

    #[test]
    fn import_record_uses_first_non_empty_line_as_payload() {
        let record = WalletRecord::from_import(
            "phase4.txt",
            b"\n bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4 \nnotes=demo\n",
        )
        .unwrap();

        assert_eq!(record.label.as_str(), "phase4");
        assert_eq!(record.payload_kind, PayloadKind::Address);
        assert_eq!(record.payload.as_str(), "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4");
    }
}
