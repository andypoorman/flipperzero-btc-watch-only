//! Bitcoin Receive Only: receive-only Bitcoin address viewer for Flipper Zero.
//!
//! Device layer: screens, input, and SD storage glue. All wallet, parsing,
//! and derivation logic lives in the library and is host-tested against
//! official BIP vectors. Nothing here ever touches private key material.

#![no_main]
#![no_std]

extern crate flipperzero_rt;

use core::cell::UnsafeCell;
use core::ffi::{c_char, c_void, CStr};
use core::mem::{self, MaybeUninit};

use flipperzero::io::Write;
use flipperzero::storage::{self, File, Storage};
use flipperzero::{error, info};
use flipperzero_rt::{entry, manifest};
use flipperzero_sys as sys;
use flipperzero_sys::furi::UnsafeRecord;
use qrcodegen_no_heap::{QrCode, QrCodeEcc, Version};

use bitcoin_receive_only::address;
use bitcoin_receive_only::bip32::{ExtendedPubKey, Network, ScriptKind, XpubError};
use bitcoin_receive_only::base58::Base58Error;
use bitcoin_receive_only::wallet::{
    parse_import, AddError, ImportError, WalletStore, FILE_BUF, IMPORT_FILE_MAX, MAX_INDEX,
    MAX_WALLETS, USED_TRACK_LIMIT,
};
use bitcoin_receive_only::{ByteWriter, FixedCString};

manifest!(
    name = "Bitcoin Receive",
    app_version = 1,
    has_icon = true,
    icon = "rustacean-10x10.icon",
    // Default is 2 KiB; secp256k1 point math plus HMAC-SHA512 needs more
    // headroom on the main thread.
    stack_size = 8192,
);

entry!(main);

const APP_DIR: &CStr = c"/ext/apps_data/bitcoin_receive_only";
const INBOX_DIR: &CStr = c"/ext/apps_data/bitcoin_receive_only/inbox";
const WALLETS_PATH: &CStr = c"/ext/apps_data/bitcoin_receive_only/wallets.txt";

/// FontSecondary fits 21 characters per line on the 128px display.
const LINE_W: usize = 21;
const LINE_BUF: usize = LINE_W + 1;
type Line = FixedCString<LINE_BUF>;

const MENU_ROWS: usize = 4;
const LIST_ROWS: usize = 4;
const MAX_IMPORT_FILES: usize = 12;
const IMPORT_NAME_BUF: usize = 40;

const QR_MARGIN_NORMAL: i32 = 2;
const QR_MARGIN_ZOOM: i32 = 0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Home,
    WalletList,
    WalletMenu,
    Address,
    AddressQr,
    AddressList,
    WalletInfo,
    ConfirmDelete,
    ImportList,
    Settings,
    About,
    Message,
}

/// How the Address screen was entered. Receive mode persists index motion
/// as the wallet's next_index; Browse mode (via the address list) does not.
#[derive(Clone, Copy, PartialEq, Eq)]
enum AddrMode {
    Receive,
    Browse,
}

struct AppState {
    screen: Screen,
    // Home / menus
    home_sel: usize,
    wallet_sel: usize,
    menu_sel: usize,
    // Active wallet + address view
    current: usize,
    addr_mode: AddrMode,
    view_index: u32,
    external: Option<ExtendedPubKey>,
    external_for: usize,
    path_line: Line,
    addr_line1: Line,
    addr_line2: Line,
    qr_payload: FixedCString<48>,
    qr_zoomed: bool,
    // Address list
    list_top: u32,
    list_sel: usize,
    list_lines: [Line; LIST_ROWS],
    // Wallet info
    info_page: usize,
    info_lines: [Line; 3],
    xpub_revealed: bool,
    // Import
    import_names: [FixedCString<IMPORT_NAME_BUF>; MAX_IMPORT_FILES],
    import_count: usize,
    import_sel: usize,
    // Settings / About
    settings_sel: usize,
    about_page: usize,
    // Message overlay
    msg_lines: [Line; 4],
    msg_return: Screen,
    // Persistence
    store: WalletStore,
    dirty: bool,
}

impl AppState {
    const fn new() -> Self {
        Self {
            screen: Screen::Home,
            home_sel: 0,
            wallet_sel: 0,
            menu_sel: 0,
            current: 0,
            addr_mode: AddrMode::Receive,
            view_index: 0,
            external: None,
            external_for: usize::MAX,
            path_line: FixedCString::new(),
            addr_line1: FixedCString::new(),
            addr_line2: FixedCString::new(),
            qr_payload: FixedCString::new(),
            qr_zoomed: false,
            list_top: 0,
            list_sel: 0,
            list_lines: [FixedCString::new(); LIST_ROWS],
            info_page: 0,
            info_lines: [FixedCString::new(); 3],
            xpub_revealed: false,
            import_names: [FixedCString::new(); MAX_IMPORT_FILES],
            import_count: 0,
            import_sel: 0,
            settings_sel: 0,
            about_page: 0,
            msg_lines: [FixedCString::new(); 4],
            msg_return: Screen::Home,
            store: WalletStore::new(),
            dirty: false,
        }
    }
}

// The GUI thread (draw_callback) and the app's main thread both touch the
// statics below. Every access happens while holding APP_MUTEX (allocated in
// main, freed after the view port is removed): draw_callback locks it for
// the whole frame, the event loop locks it around handle_input, and the
// startup/exit accesses in main lock it as well. QR_BUFFERS is only used
// from draw_callback and FILE_BUFFER only from save_store, but both are
// covered by the same lock for a single auditable rule.
//
// SAFETY (for the Sync impls): see the locking protocol above.
struct GlobalState(UnsafeCell<AppState>);
unsafe impl Sync for GlobalState {}
static STATE: GlobalState = GlobalState(UnsafeCell::new(AppState::new()));

// A P2WPKH address (~42 chars) needs QR version 4; a BIP21 URI a couple
// more. Cap at version 10 so the two scratch buffers stay ~0.4 KB each
// instead of ~3.9 KB at Version::MAX, saving ~7 KB of scarce RAM. Payloads
// that would exceed this fail gracefully via the encode_text Err arm.
const QR_MAX_VERSION: Version = Version::new(10);

struct QrBuffers {
    temp: [u8; QR_MAX_VERSION.buffer_len()],
    out: [u8; QR_MAX_VERSION.buffer_len()],
}
struct GlobalQrBuffers(UnsafeCell<QrBuffers>);
unsafe impl Sync for GlobalQrBuffers {}
static QR_BUFFERS: GlobalQrBuffers = GlobalQrBuffers(UnsafeCell::new(QrBuffers {
    temp: [0; QR_MAX_VERSION.buffer_len()],
    out: [0; QR_MAX_VERSION.buffer_len()],
}));

struct GlobalFileBuffer(UnsafeCell<[u8; FILE_BUF]>);
unsafe impl Sync for GlobalFileBuffer {}
static FILE_BUFFER: GlobalFileBuffer = GlobalFileBuffer(UnsafeCell::new([0; FILE_BUF]));

/// RAII guard for the app mutex; blocks until acquired.
struct Lock(*mut sys::FuriMutex);

impl Lock {
    fn take(mutex: *mut sys::FuriMutex) -> Self {
        let status = unsafe { sys::furi_mutex_acquire(mutex, u32::MAX) };
        assert!(status == sys::FuriStatusOk, "mutex acquire failed");
        Self(mutex)
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        unsafe { sys::furi_mutex_release(self.0) };
    }
}

// ---------------------------------------------------------------------------
// Entry point and event loop
// ---------------------------------------------------------------------------

extern "C" fn draw_callback(canvas: *mut sys::Canvas, ctx: *mut c_void) {
    let _lock = Lock::take(ctx as *mut sys::FuriMutex);
    unsafe {
        sys::canvas_clear(canvas);
        let state = &*STATE.0.get();
        match state.screen {
            Screen::Home => draw_home(canvas, state),
            Screen::WalletList => draw_wallet_list(canvas, state),
            Screen::WalletMenu => draw_wallet_menu(canvas, state),
            Screen::Address => draw_address(canvas, state),
            Screen::AddressQr => draw_address_qr(canvas, state),
            Screen::AddressList => draw_address_list(canvas, state),
            Screen::WalletInfo => draw_wallet_info(canvas, state),
            Screen::ConfirmDelete => draw_confirm_delete(canvas, state),
            Screen::ImportList => draw_import_list(canvas, state),
            Screen::Settings => draw_settings(canvas, state),
            Screen::About => draw_about(canvas, state),
            Screen::Message => draw_message(canvas, state),
        }
    }
}

extern "C" fn input_callback(input_event: *mut sys::InputEvent, ctx: *mut c_void) {
    unsafe {
        let event_queue = ctx as *mut sys::FuriMessageQueue;
        sys::furi_message_queue_put(event_queue, input_event.cast(), 0);
    }
}

fn main(_args: Option<&CStr>) -> i32 {
    info!("Bitcoin Receive Only starting");

    ensure_app_dirs();

    unsafe {
        let mutex = sys::furi_mutex_alloc(sys::FuriMutexTypeNormal);

        {
            let _lock = Lock::take(mutex);
            let state = &mut *STATE.0.get();
            load_store(state);
        }

        let event_queue =
            sys::furi_message_queue_alloc(8, mem::size_of::<sys::InputEvent>() as u32)
                as *mut sys::FuriMessageQueue;
        let view_port = sys::view_port_alloc();

        sys::view_port_draw_callback_set(view_port, Some(draw_callback), mutex.cast());
        sys::view_port_input_callback_set(view_port, Some(input_callback), event_queue.cast());

        let gui = UnsafeRecord::open(c"gui");
        sys::gui_add_view_port(gui.as_ptr(), view_port, sys::GuiLayerFullscreen);
        sys::view_port_update(view_port);

        let mut event = MaybeUninit::<sys::InputEvent>::uninit();
        let mut running = true;

        while running {
            if sys::furi_message_queue_get(event_queue, event.as_mut_ptr().cast(), 100)
                == sys::FuriStatusOk
            {
                let event = event.assume_init();
                let arrows = event.key == sys::InputKeyLeft
                    || event.key == sys::InputKeyRight
                    || event.key == sys::InputKeyUp
                    || event.key == sys::InputKeyDown;
                let accepted = event.type_ == sys::InputTypeShort
                    || (arrows && event.type_ == sys::InputTypeRepeat);

                if accepted {
                    {
                        let _lock = Lock::take(mutex);
                        let state = &mut *STATE.0.get();
                        running = handle_input(state, event.key);
                    }
                    sys::view_port_update(view_port);
                }
            }
        }

        {
            let _lock = Lock::take(mutex);
            let state = &mut *STATE.0.get();
            if state.dirty {
                save_store(state);
            }
        }

        sys::view_port_enabled_set(view_port, false);
        sys::gui_remove_view_port(gui.as_ptr(), view_port);
        sys::view_port_free(view_port);
        sys::furi_message_queue_free(event_queue);
        // After gui_remove_view_port no draw can be in flight, so the
        // mutex has no remaining users.
        sys::furi_mutex_free(mutex);
    }

    0
}

// ---------------------------------------------------------------------------
// Input handling
// ---------------------------------------------------------------------------

/// Returns false when the app should exit.
fn handle_input(state: &mut AppState, key: sys::InputKey) -> bool {
    match state.screen {
        Screen::Home => handle_home(state, key),
        Screen::WalletList => handle_wallet_list(state, key),
        Screen::WalletMenu => handle_wallet_menu(state, key),
        Screen::Address => handle_address(state, key),
        Screen::AddressQr => handle_address_qr(state, key),
        Screen::AddressList => handle_address_list(state, key),
        Screen::WalletInfo => handle_wallet_info(state, key),
        Screen::ConfirmDelete => handle_confirm_delete(state, key),
        Screen::ImportList => handle_import_list(state, key),
        Screen::Settings => handle_settings(state, key),
        Screen::About => handle_about(state, key),
        Screen::Message => handle_message(state, key),
    }
}

const HOME_ITEMS: usize = 4;

fn handle_home(state: &mut AppState, key: sys::InputKey) -> bool {
    match key {
        sys::InputKeyUp => state.home_sel = state.home_sel.saturating_sub(1),
        sys::InputKeyDown => state.home_sel = (state.home_sel + 1).min(HOME_ITEMS - 1),
        sys::InputKeyOk => match state.home_sel {
            0 => state.screen = Screen::WalletList,
            1 => enter_import_list(state),
            2 => state.screen = Screen::Settings,
            3 => {
                state.about_page = 0;
                state.screen = Screen::About;
            }
            _ => {}
        },
        sys::InputKeyBack => {
            if state.dirty {
                save_store(state);
            }
            return false;
        }
        _ => {}
    }
    true
}

fn handle_wallet_list(state: &mut AppState, key: sys::InputKey) -> bool {
    match key {
        sys::InputKeyUp => state.wallet_sel = state.wallet_sel.saturating_sub(1),
        sys::InputKeyDown => {
            if state.store.count > 0 {
                state.wallet_sel = (state.wallet_sel + 1).min(state.store.count - 1);
            }
        }
        sys::InputKeyOk => {
            if state.store.count > 0 {
                state.current = state.wallet_sel;
                state.menu_sel = 0;
                state.screen = Screen::WalletMenu;
            }
        }
        sys::InputKeyBack => state.screen = Screen::Home,
        _ => {}
    }
    true
}

const WALLET_MENU_ITEMS: usize = 4;

fn handle_wallet_menu(state: &mut AppState, key: sys::InputKey) -> bool {
    match key {
        sys::InputKeyUp => state.menu_sel = state.menu_sel.saturating_sub(1),
        sys::InputKeyDown => state.menu_sel = (state.menu_sel + 1).min(WALLET_MENU_ITEMS - 1),
        sys::InputKeyOk => match state.menu_sel {
            0 => enter_address(state, AddrMode::Receive),
            1 => enter_address_list(state),
            2 => enter_wallet_info(state),
            3 => state.screen = Screen::ConfirmDelete,
            _ => {}
        },
        sys::InputKeyBack => state.screen = Screen::WalletList,
        _ => {}
    }
    true
}

fn handle_address(state: &mut AppState, key: sys::InputKey) -> bool {
    match key {
        sys::InputKeyLeft => {
            if state.view_index > 0 {
                set_view_index(state, state.view_index - 1);
            }
        }
        sys::InputKeyRight => {
            if state.view_index < MAX_INDEX {
                set_view_index(state, state.view_index + 1);
            }
        }
        sys::InputKeyUp => toggle_used_current(state),
        sys::InputKeyOk => {
            state.qr_zoomed = false;
            state.screen = Screen::AddressQr;
        }
        sys::InputKeyBack => {
            if state.dirty {
                save_store(state);
            }
            match state.addr_mode {
                AddrMode::Receive => state.screen = Screen::WalletMenu,
                AddrMode::Browse => {
                    // Keep the browsed index visible in the list.
                    state.list_top = state.view_index - (state.view_index % LIST_ROWS as u32);
                    state.list_sel = (state.view_index - state.list_top) as usize;
                    refresh_address_list(state);
                    state.screen = Screen::AddressList;
                }
            }
        }
        _ => {}
    }
    true
}

fn handle_address_qr(state: &mut AppState, key: sys::InputKey) -> bool {
    match key {
        sys::InputKeyOk => state.qr_zoomed = !state.qr_zoomed,
        sys::InputKeyBack => {
            state.qr_zoomed = false;
            state.screen = Screen::Address;
        }
        _ => {}
    }
    true
}

fn handle_address_list(state: &mut AppState, key: sys::InputKey) -> bool {
    match key {
        sys::InputKeyUp => {
            if state.list_sel > 0 {
                state.list_sel -= 1;
            } else if state.list_top > 0 {
                state.list_top -= 1;
                refresh_address_list(state);
            }
        }
        sys::InputKeyDown => {
            if state.list_sel < LIST_ROWS - 1 {
                state.list_sel += 1;
            } else if state.list_top + (LIST_ROWS as u32) <= MAX_INDEX {
                state.list_top += 1;
                refresh_address_list(state);
            }
        }
        sys::InputKeyLeft => {
            state.list_top = state.list_top.saturating_sub(LIST_ROWS as u32);
            refresh_address_list(state);
        }
        sys::InputKeyRight => {
            if state.list_top + (LIST_ROWS as u32) * 2 - 1 <= MAX_INDEX {
                state.list_top += LIST_ROWS as u32;
                refresh_address_list(state);
            }
        }
        sys::InputKeyOk => {
            let index = state.list_top + state.list_sel as u32;
            state.addr_mode = AddrMode::Browse;
            state.view_index = index;
            if refresh_address_view(state) {
                state.screen = Screen::Address;
            }
        }
        sys::InputKeyBack => state.screen = Screen::WalletMenu,
        _ => {}
    }
    true
}

fn handle_wallet_info(state: &mut AppState, key: sys::InputKey) -> bool {
    let pages = info_page_count(state);
    match key {
        sys::InputKeyLeft => {
            state.info_page = state.info_page.saturating_sub(1);
            refresh_wallet_info(state);
        }
        sys::InputKeyRight => {
            state.info_page = (state.info_page + 1).min(pages - 1);
            refresh_wallet_info(state);
        }
        sys::InputKeyOk => {
            // Reveal is only meaningful on the xpub page.
            if state.info_page == 2 && !state.xpub_revealed {
                state.xpub_revealed = true;
                refresh_wallet_info(state);
            }
        }
        sys::InputKeyBack => {
            state.xpub_revealed = false;
            state.screen = Screen::WalletMenu;
        }
        _ => {}
    }
    true
}

fn handle_confirm_delete(state: &mut AppState, key: sys::InputKey) -> bool {
    match key {
        sys::InputKeyOk => {
            state.store.remove(state.current);
            state.external = None;
            state.external_for = usize::MAX;
            if state.wallet_sel >= state.store.count && state.wallet_sel > 0 {
                state.wallet_sel = state.store.count.saturating_sub(1);
            }
            save_store(state);
            state.screen = Screen::WalletList;
        }
        sys::InputKeyBack => state.screen = Screen::WalletMenu,
        _ => {}
    }
    true
}

fn handle_import_list(state: &mut AppState, key: sys::InputKey) -> bool {
    match key {
        sys::InputKeyUp => state.import_sel = state.import_sel.saturating_sub(1),
        sys::InputKeyDown => {
            if state.import_count > 0 {
                state.import_sel = (state.import_sel + 1).min(state.import_count - 1);
            }
        }
        sys::InputKeyOk => {
            if state.import_count > 0 {
                import_selected_file(state);
            }
        }
        sys::InputKeyBack => state.screen = Screen::Home,
        _ => {}
    }
    true
}

const SETTINGS_ITEMS: usize = 4;

fn handle_settings(state: &mut AppState, key: sys::InputKey) -> bool {
    match key {
        sys::InputKeyUp => state.settings_sel = state.settings_sel.saturating_sub(1),
        sys::InputKeyDown => {
            state.settings_sel = (state.settings_sel + 1).min(SETTINGS_ITEMS - 1)
        }
        sys::InputKeyOk => {
            if state.settings_sel == 0 {
                state.store.hide_xpub = !state.store.hide_xpub;
                save_store(state);
            }
        }
        sys::InputKeyBack => state.screen = Screen::Home,
        _ => {}
    }
    true
}

const ABOUT_PAGES: usize = 4;

fn handle_about(state: &mut AppState, key: sys::InputKey) -> bool {
    match key {
        sys::InputKeyLeft => state.about_page = state.about_page.saturating_sub(1),
        sys::InputKeyRight => state.about_page = (state.about_page + 1).min(ABOUT_PAGES - 1),
        sys::InputKeyBack => state.screen = Screen::Home,
        _ => {}
    }
    true
}

fn handle_message(state: &mut AppState, key: sys::InputKey) -> bool {
    if key == sys::InputKeyOk || key == sys::InputKeyBack {
        state.screen = state.msg_return;
    }
    true
}

// ---------------------------------------------------------------------------
// Screen entry and refresh helpers
// ---------------------------------------------------------------------------

fn show_message(state: &mut AppState, lines: [&str; 4], return_to: Screen) {
    for (slot, text) in state.msg_lines.iter_mut().zip(lines.iter()) {
        slot.set_str(text);
    }
    state.msg_return = return_to;
    state.screen = Screen::Message;
}

fn enter_address(state: &mut AppState, mode: AddrMode) {
    state.addr_mode = mode;
    state.view_index = state.store.wallets[state.current].next_index.min(MAX_INDEX);
    if refresh_address_view(state) {
        state.screen = Screen::Address;
    }
}

fn enter_address_list(state: &mut AppState) {
    state.list_top = 0;
    state.list_sel = 0;
    refresh_address_list(state);
    state.screen = Screen::AddressList;
}

fn enter_wallet_info(state: &mut AppState) {
    state.info_page = 0;
    state.xpub_revealed = !state.store.hide_xpub;
    refresh_wallet_info(state);
    state.screen = Screen::WalletInfo;
}

fn set_view_index(state: &mut AppState, index: u32) {
    state.view_index = index;
    if state.addr_mode == AddrMode::Receive {
        state.store.wallets[state.current].next_index = index;
        state.dirty = true;
    }
    refresh_address_view(state);
}

fn toggle_used_current(state: &mut AppState) {
    let index = state.view_index;
    match state.store.wallets[state.current].toggle_used(index) {
        Some(_) => {
            save_store(state);
            refresh_address_view(state);
        }
        None => {
            let return_to = state.screen;
            show_message(
                state,
                [
                    "Used marks only",
                    "cover indexes",
                    "0 to 127.",
                    "",
                ],
                return_to,
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Derivation display
// ---------------------------------------------------------------------------

/// Derives (and caches) the external-chain node for the current wallet.
fn external_node(state: &mut AppState) -> Result<ExtendedPubKey, XpubError> {
    if state.external_for == state.current {
        if let Some(node) = state.external {
            return Ok(node);
        }
    }
    let node = state.store.wallets[state.current].key.derive_child(0)?;
    state.external = Some(node);
    state.external_for = state.current;
    Ok(node)
}

fn derive_address_at(state: &mut AppState, index: u32) -> Result<address::Address, XpubError> {
    let node = external_node(state)?;
    let child = node.derive_child(index)?;
    Ok(address::p2wpkh(&child.public_key, child.network))
}

/// Rebuilds path/address lines and the QR payload for view_index.
/// On derivation failure shows a message and returns false.
fn refresh_address_view(state: &mut AppState) -> bool {
    match derive_address_at(state, state.view_index) {
        Ok(addr) => {
            let text = addr.as_str();
            let split = text.len().min(LINE_W);
            state.addr_line1.set_str(&text[..split]);
            state.addr_line2.set_str(&text[split..]);
            state.qr_payload.set_str(text);
            build_path_line(state);
            true
        }
        Err(_) => {
            let return_to = match state.addr_mode {
                AddrMode::Receive => Screen::WalletMenu,
                AddrMode::Browse => Screen::AddressList,
            };
            show_message(
                state,
                [
                    "Derivation failed",
                    "at this index.",
                    "Try another index",
                    "or re-import.",
                ],
                return_to,
            );
            false
        }
    }
}

fn build_path_line(state: &mut AppState) {
    let wallet = &state.store.wallets[state.current];
    let coin: u32 = match wallet.key.network {
        Network::Mainnet => 0,
        Network::Testnet => 1,
    };

    let mut buf = [0u8; 32];
    let mut writer = ByteWriter::new(&mut buf);
    writer.push(b"m/84'/");
    writer.push_u32(coin);
    writer.push(b"'/");
    writer.push_u32(wallet.account_display);
    writer.push(b"'/0/");
    writer.push_u32(state.view_index);
    let len = writer.len();
    state.path_line.set_bytes(&buf[..len]);
}

fn refresh_address_list(state: &mut AppState) {
    for row in 0..LIST_ROWS {
        let index = state.list_top + row as u32;
        let used = state.store.wallets[state.current].is_used(index);

        let mut buf = [0u8; LINE_W];
        let mut writer = ByteWriter::new(&mut buf);
        writer.push_u32(index);
        writer.push(if used { b"* " } else { b"  " });

        match derive_address_at(state, index) {
            Ok(addr) => {
                let text = addr.as_str().as_bytes();
                let space = LINE_W.saturating_sub(writer.len());
                let take = text.len().min(space);
                writer.push(&text[..take]);
            }
            Err(_) => writer.push(b"(error)"),
        }

        let len = writer.len();
        state.list_lines[row].set_bytes(&buf[..len]);
    }
}

fn info_page_count(state: &AppState) -> usize {
    if state.xpub_revealed {
        4
    } else {
        3
    }
}

fn refresh_wallet_info(state: &mut AppState) {
    let pages = info_page_count(state);
    if state.info_page >= pages {
        state.info_page = pages - 1;
    }

    let wallet = &state.store.wallets[state.current];
    for line in state.info_lines.iter_mut() {
        line.clear();
    }

    match state.info_page {
        0 => {
            let mut buf = [0u8; 32];
            let mut writer = ByteWriter::new(&mut buf);
            writer.push(b"Network: ");
            writer.push(match wallet.key.network {
                Network::Mainnet => b"Mainnet".as_slice(),
                Network::Testnet => b"Testnet".as_slice(),
            });
            let len = writer.len();
            state.info_lines[0].set_bytes(&buf[..len]);

            state.info_lines[1].set_str(match wallet.key.script {
                ScriptKind::P2wpkh => "Type: BIP84 native",
                ScriptKind::Generic => "Type: BIP84 assumed",
                ScriptKind::P2shP2wpkh => "Type: unsupported",
            });

            let mut buf = [0u8; 32];
            let mut writer = ByteWriter::new(&mut buf);
            writer.push(b"Account: ");
            writer.push_u32(wallet.account_display);
            let len = writer.len();
            state.info_lines[2].set_bytes(&buf[..len]);
        }
        1 => {
            let mut buf = [0u8; 32];
            let mut writer = ByteWriter::new(&mut buf);
            writer.push(b"Depth: ");
            writer.push_u32(u32::from(wallet.key.depth));
            let len = writer.len();
            state.info_lines[0].set_bytes(&buf[..len]);

            let mut buf = [0u8; 32];
            let mut writer = ByteWriter::new(&mut buf);
            writer.push(b"Parent fp: ");
            push_hex(&mut writer, &wallet.key.parent_fingerprint);
            let len = writer.len();
            state.info_lines[1].set_bytes(&buf[..len]);

            let mut buf = [0u8; 32];
            let mut writer = ByteWriter::new(&mut buf);
            writer.push(b"Used marks: ");
            let mut used_count: u32 = 0;
            for index in 0..USED_TRACK_LIMIT {
                if wallet.is_used(index) {
                    used_count += 1;
                }
            }
            writer.push_u32(used_count);
            let len = writer.len();
            state.info_lines[2].set_bytes(&buf[..len]);
        }
        _ => {
            // xpub pages: page 2 = chars 0..63 (or hidden), page 3 = the rest.
            let xpub = wallet.xpub_str.as_str();
            if !state.xpub_revealed {
                let head = &xpub[..xpub.len().min(12)];
                let mut buf = [0u8; LINE_W];
                let mut writer = ByteWriter::new(&mut buf);
                writer.push(head.as_bytes());
                writer.push(b"...");
                let len = writer.len();
                state.info_lines[0].set_bytes(&buf[..len]);
                state.info_lines[1].set_str("xpub hidden.");
                state.info_lines[2].set_str("OK: reveal");
            } else {
                let page_index = state.info_page - 2;
                let start = page_index * LINE_W * 3;
                for row in 0..3 {
                    let from = start + row * LINE_W;
                    if from >= xpub.len() {
                        break;
                    }
                    let to = (from + LINE_W).min(xpub.len());
                    state.info_lines[row].set_str(&xpub[from..to]);
                }
            }
        }
    }
}

fn push_hex(writer: &mut ByteWriter<'_>, bytes: &[u8]) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for &byte in bytes {
        writer.push(&[HEX[(byte >> 4) as usize], HEX[(byte & 0x0f) as usize]]);
    }
}

// ---------------------------------------------------------------------------
// Storage
// ---------------------------------------------------------------------------

fn ensure_app_dirs() {
    let storage = Storage::open();
    unsafe {
        // Both calls return FSE_EXIST when already present; that is fine.
        sys::storage_common_mkdir(storage.as_ptr(), APP_DIR.as_ptr());
        sys::storage_common_mkdir(storage.as_ptr(), INBOX_DIR.as_ptr());
    }
}

fn load_store(state: &mut AppState) {
    match storage::read_to_string(WALLETS_PATH) {
        Ok(contents) => {
            let (store, skipped) = WalletStore::parse(contents.to_bytes());
            info!("wallets loaded count={} skipped={}", store.count, skipped);
            state.store = store;
            if skipped > 0 {
                show_message(
                    state,
                    [
                        "Some saved wallets",
                        "could not be read",
                        "and were skipped.",
                        "",
                    ],
                    Screen::Home,
                );
            }
        }
        Err(flipperzero::io::Error::NotExists) => {
            info!("no wallets file yet");
        }
        Err(error) => {
            error!("wallets load failed: {}", error);
            show_message(
                state,
                [
                    "Could not read",
                    "wallets file from",
                    "SD card.",
                    "",
                ],
                Screen::Home,
            );
        }
    }
}

fn save_store(state: &mut AppState) -> bool {
    let buffer = unsafe { &mut *FILE_BUFFER.0.get() };
    let Some(len) = state.store.serialize(buffer) else {
        error!("wallet serialize overflow");
        return false;
    };

    let result = File::create(WALLETS_PATH).and_then(|mut file| file.write_all(&buffer[..len]));
    match result {
        Ok(()) => {
            state.dirty = false;
            true
        }
        Err(error) => {
            error!("wallets save failed: {}", error);
            let return_to = state.screen;
            show_message(
                state,
                [
                    "Saving wallets",
                    "failed. Check the",
                    "SD card.",
                    "",
                ],
                return_to,
            );
            false
        }
    }
}

fn enter_import_list(state: &mut AppState) {
    scan_inbox(state);
    state.import_sel = 0;
    state.screen = Screen::ImportList;
}

fn scan_inbox(state: &mut AppState) {
    state.import_count = 0;

    let storage = Storage::open();
    unsafe {
        let dir = sys::storage_file_alloc(storage.as_ptr());
        if sys::storage_dir_open(dir, INBOX_DIR.as_ptr()) {
            let mut info = MaybeUninit::<sys::FileInfo>::zeroed();
            let mut name = [0u8; IMPORT_NAME_BUF];

            while state.import_count < MAX_IMPORT_FILES
                && sys::storage_dir_read(
                    dir,
                    info.as_mut_ptr(),
                    name.as_mut_ptr().cast(),
                    IMPORT_NAME_BUF as u16,
                )
            {
                let entry = info.assume_init_ref();
                if entry.flags & sys::FSF_DIRECTORY.0 != 0 {
                    continue;
                }
                let Ok(cstr) = CStr::from_bytes_until_nul(&name) else {
                    continue;
                };
                let bytes = cstr.to_bytes();
                if !bytes.ends_with(b".txt") {
                    continue;
                }
                state.import_names[state.import_count].set_bytes(bytes);
                state.import_count += 1;
            }
        }
        sys::storage_dir_close(dir);
        sys::storage_file_free(dir);
    }
}

fn import_selected_file(state: &mut AppState) {
    // Build the absolute path with a trailing NUL.
    let name = state.import_names[state.import_sel];
    let mut path = [0u8; 96];
    let mut writer = ByteWriter::new(&mut path);
    writer.push(INBOX_DIR.to_bytes());
    writer.push(b"/");
    writer.push(name.as_str().as_bytes());
    writer.push(&[0]);
    if writer.overflowed() {
        show_message(state, ["File name too long.", "", "", ""], Screen::ImportList);
        return;
    }
    let len = writer.len();
    let Ok(path_cstr) = CStr::from_bytes_with_nul(&path[..len]) else {
        show_message(state, ["Bad file name.", "", "", ""], Screen::ImportList);
        return;
    };

    // Refuse oversized files before reading them into memory.
    let storage = Storage::open();
    let mut info = MaybeUninit::<sys::FileInfo>::zeroed();
    let stat_ok = unsafe {
        sys::storage_common_stat(storage.as_ptr(), path_cstr.as_ptr(), info.as_mut_ptr())
            == sys::FSE_OK
    };
    drop(storage);
    if stat_ok {
        let size = unsafe { info.assume_init_ref().size };
        if size > IMPORT_FILE_MAX {
            show_message(
                state,
                ["File too large.", "Imports are under", "2 KB of text.", ""],
                Screen::ImportList,
            );
            return;
        }
    }

    let contents = match storage::read_to_string(path_cstr) {
        Ok(contents) => contents,
        Err(error) => {
            error!("import read failed: {}", error);
            show_message(
                state,
                ["Could not read", "that file from", "the SD card.", ""],
                Screen::ImportList,
            );
            return;
        }
    };

    match parse_import(contents.to_bytes()) {
        Ok(candidate) => match state.store.add(&candidate) {
            Ok(slot) => {
                if save_store(state) {
                    state.wallet_sel = slot;
                    show_message(
                        state,
                        [
                            "Imported.",
                            "Verify the first",
                            "address against",
                            "your wallet app!",
                        ],
                        Screen::WalletList,
                    );
                }
            }
            Err(AddError::Duplicate) => show_message(
                state,
                ["Already imported.", "", "", ""],
                Screen::ImportList,
            ),
            Err(AddError::Full) => show_message(
                state,
                ["Wallet list full.", "Delete one first.", "(max 8 wallets)", ""],
                Screen::ImportList,
            ),
        },
        Err(error) => show_import_error(state, error),
    }
}

fn show_import_error(state: &mut AppState, error: ImportError) {
    let lines: [&str; 4] = match error {
        ImportError::Empty => ["No xpub found.", "Put the xpub on", "the first line.", ""],
        ImportError::WrappedSegwit => [
            "ypub/upub not",
            "supported. Use a",
            "BIP84 zpub (or",
            "vpub) instead.",
        ],
        ImportError::Xpub(reason) => match reason {
            XpubError::Base58(Base58Error::BadChecksum) => [
                "Checksum invalid.",
                "The key was typed",
                "or copied wrong.",
                "",
            ],
            XpubError::Base58(Base58Error::InvalidCharacter) => [
                "Not valid base58.",
                "Check the first",
                "line of the file.",
                "",
            ],
            XpubError::UnknownVersion => [
                "Unsupported key.",
                "Use xpub zpub",
                "tpub or vpub.",
                "Never a privkey!",
            ],
            XpubError::WrongLength | XpubError::Base58(_) => [
                "Wrong length for",
                "an extended key.",
                "",
                "",
            ],
            _ => ["Invalid key data.", "", "", ""],
        },
    };
    show_message(state, lines, Screen::ImportList);
}

// ---------------------------------------------------------------------------
// Drawing
// ---------------------------------------------------------------------------

const MENU_Y: [i32; MENU_ROWS] = [21, 31, 41, 51];
const TEXT_Y: [i32; 3] = [24, 36, 48];
const MSG_Y: [i32; 4] = [21, 31, 41, 51];

unsafe fn draw_title(canvas: *mut sys::Canvas, title: *const c_char) {
    unsafe {
        sys::canvas_set_font(canvas, sys::FontPrimary);
        sys::canvas_draw_str(canvas, 2, 10, title);
        sys::canvas_set_font(canvas, sys::FontSecondary);
    }
}

unsafe fn draw_footer(canvas: *mut sys::Canvas, left: *const c_char, right: *const c_char) {
    unsafe {
        sys::canvas_draw_line(canvas, 0, 54, 127, 54);
        sys::canvas_set_font(canvas, sys::FontSecondary);
        sys::canvas_draw_str(canvas, 2, 63, left);
        sys::canvas_draw_str(canvas, 78, 63, right);
    }
}

unsafe fn draw_menu_rows(
    canvas: *mut sys::Canvas,
    items: &[*const c_char],
    selected: usize,
    window_top: usize,
) {
    unsafe {
        sys::canvas_set_font(canvas, sys::FontSecondary);
        for (row, item) in items
            .iter()
            .enumerate()
            .skip(window_top)
            .take(MENU_ROWS)
        {
            let y = MENU_Y[row - window_top];
            if row == selected {
                sys::canvas_draw_str(canvas, 2, y, c">".as_ptr());
            }
            sys::canvas_draw_str(canvas, 10, y, *item);
        }
    }
}

unsafe fn draw_badge(canvas: *mut sys::Canvas, text: *const c_char, width: i32) {
    unsafe {
        sys::canvas_draw_box(canvas, 128 - width, 0, width as usize, 9);
        sys::canvas_set_color(canvas, sys::ColorWhite);
        sys::canvas_set_font(canvas, sys::FontSecondary);
        sys::canvas_draw_str(canvas, 128 - width + 2, 7, text);
        sys::canvas_set_color(canvas, sys::ColorBlack);
    }
}

unsafe fn draw_page_dots(canvas: *mut sys::Canvas, count: usize, active: usize) {
    unsafe {
        for slot in 0..count {
            let x = (128 - (count as i32 * 5)) + (slot as i32 * 5);
            if slot == active {
                sys::canvas_draw_box(canvas, x, 2, 3, 3);
            } else {
                sys::canvas_draw_frame(canvas, x, 2, 3, 3);
            }
        }
    }
}

unsafe fn draw_home(canvas: *mut sys::Canvas, state: &AppState) {
    unsafe {
        draw_title(canvas, c"Bitcoin Receive".as_ptr());
        let items = [
            c"Wallets".as_ptr(),
            c"Import".as_ptr(),
            c"Settings".as_ptr(),
            c"About".as_ptr(),
        ];
        draw_menu_rows(canvas, &items, state.home_sel, 0);
        draw_footer(canvas, c"Receive-only".as_ptr(), c"Back: exit".as_ptr());
    }
}

unsafe fn draw_wallet_list(canvas: *mut sys::Canvas, state: &AppState) {
    unsafe {
        draw_title(canvas, c"Wallets".as_ptr());

        if state.store.count == 0 {
            sys::canvas_draw_str(canvas, 2, TEXT_Y[0], c"No wallets yet.".as_ptr());
            sys::canvas_draw_str(canvas, 2, TEXT_Y[1], c"Put an xpub .txt in".as_ptr());
            sys::canvas_draw_str(canvas, 2, TEXT_Y[2], c"apps_data inbox.".as_ptr());
            draw_footer(canvas, c"Import from Home".as_ptr(), c"Back".as_ptr());
            return;
        }

        let window_top = if state.wallet_sel >= MENU_ROWS {
            state.wallet_sel - MENU_ROWS + 1
        } else {
            0
        };
        let mut items: [*const c_char; MAX_WALLETS] = [c"".as_ptr(); MAX_WALLETS];
        for slot in 0..state.store.count {
            items[slot] = state.store.wallets[slot].label.as_ptr();
        }
        draw_menu_rows(
            canvas,
            &items[..state.store.count],
            state.wallet_sel,
            window_top,
        );
        draw_footer(canvas, c"OK: open".as_ptr(), c"Back".as_ptr());
    }
}

unsafe fn draw_wallet_menu(canvas: *mut sys::Canvas, state: &AppState) {
    unsafe {
        draw_title(canvas, state.store.wallets[state.current].label.as_ptr());
        let items = [
            c"Receive address".as_ptr(),
            c"Address list".as_ptr(),
            c"Wallet info".as_ptr(),
            c"Delete wallet".as_ptr(),
        ];
        draw_menu_rows(canvas, &items, state.menu_sel, 0);
        draw_footer(canvas, c"OK: select".as_ptr(), c"Back".as_ptr());
    }
}

unsafe fn draw_address(canvas: *mut sys::Canvas, state: &AppState) {
    unsafe {
        draw_title(canvas, state.store.wallets[state.current].label.as_ptr());
        if state.store.wallets[state.current].is_used(state.view_index) {
            draw_badge(canvas, c"USED".as_ptr(), 30);
        }

        sys::canvas_set_font(canvas, sys::FontSecondary);
        sys::canvas_draw_str(canvas, 2, TEXT_Y[0], state.path_line.as_ptr());
        sys::canvas_draw_str(canvas, 2, TEXT_Y[1], state.addr_line1.as_ptr());
        sys::canvas_draw_str(canvas, 2, TEXT_Y[2], state.addr_line2.as_ptr());

        draw_footer(canvas, c"OK:QR  ^:used".as_ptr(), c"<>: idx".as_ptr());
    }
}

unsafe fn draw_address_qr(canvas: *mut sys::Canvas, state: &AppState) {
    unsafe {
        let zoomed = state.qr_zoomed;
        if !zoomed {
            // Titled from the content's perspective: whoever scans this QR
            // is the SENDER, so "Scan to receive" read backwards to them.
            draw_title(canvas, c"Receive address".as_ptr());
        }

        let buffers = &mut *QR_BUFFERS.0.get();
        match QrCode::encode_text(
            state.qr_payload.as_str(),
            &mut buffers.temp,
            &mut buffers.out,
            QrCodeEcc::Medium,
            Version::MIN,
            QR_MAX_VERSION,
            None,
            true,
        ) {
            Ok(qr) => {
                draw_qr_matrix(canvas, &qr, zoomed);
                if zoomed {
                    draw_badge(canvas, c"ZOOM".as_ptr(), 30);
                } else {
                    draw_footer(canvas, c"OK: zoom".as_ptr(), c"Back".as_ptr());
                }
            }
            Err(_) => {
                draw_title(canvas, c"QR error".as_ptr());
                sys::canvas_draw_str(canvas, 2, TEXT_Y[0], c"QR encode failed".as_ptr());
                draw_footer(canvas, c"".as_ptr(), c"Back".as_ptr());
            }
        }
    }
}

unsafe fn draw_qr_matrix(canvas: *mut sys::Canvas, qr: &QrCode, zoomed: bool) {
    let qr_size = qr.size() as i32;
    let margin = if zoomed { QR_MARGIN_ZOOM } else { QR_MARGIN_NORMAL };
    let full_size = qr_size + (margin * 2);
    let scale_x = 128 / full_size;
    let available_height = if zoomed { 64 } else { 52 };
    let scale_y = available_height / full_size;
    let scale = if scale_x < scale_y { scale_x } else { scale_y }.max(1);
    let x_offset = (128 - (full_size * scale)) / 2;
    let y_offset = if zoomed {
        (64 - (full_size * scale)) / 2
    } else {
        11 + ((43 - (full_size * scale)) / 2)
    };

    for y in 0..qr_size {
        for x in 0..qr_size {
            if qr.get_module(x, y) {
                let px = x_offset + (x + margin) * scale;
                let py = y_offset + (y + margin) * scale;
                unsafe { sys::canvas_draw_box(canvas, px, py, scale as usize, scale as usize) };
            }
        }
    }
}

unsafe fn draw_address_list(canvas: *mut sys::Canvas, state: &AppState) {
    unsafe {
        draw_title(canvas, c"Addresses".as_ptr());

        sys::canvas_set_font(canvas, sys::FontSecondary);
        for row in 0..LIST_ROWS {
            let y = MENU_Y[row];
            if row == state.list_sel {
                sys::canvas_draw_str(canvas, 2, y, c">".as_ptr());
            }
            sys::canvas_draw_str(canvas, 10, y, state.list_lines[row].as_ptr());
        }

        draw_footer(canvas, c"OK: open".as_ptr(), c"<>: page".as_ptr());
    }
}

unsafe fn draw_wallet_info(canvas: *mut sys::Canvas, state: &AppState) {
    unsafe {
        draw_title(canvas, c"Wallet info".as_ptr());
        draw_page_dots(canvas, info_page_count(state), state.info_page);

        sys::canvas_set_font(canvas, sys::FontSecondary);
        for (row, line) in state.info_lines.iter().enumerate() {
            sys::canvas_draw_str(canvas, 2, TEXT_Y[row], line.as_ptr());
        }

        let left = if state.info_page == 2 && !state.xpub_revealed {
            c"OK: reveal".as_ptr()
        } else {
            c"<>: page".as_ptr()
        };
        draw_footer(canvas, left, c"Back".as_ptr());
    }
}

unsafe fn draw_confirm_delete(canvas: *mut sys::Canvas, state: &AppState) {
    unsafe {
        draw_title(canvas, c"Delete wallet?".as_ptr());
        sys::canvas_set_font(canvas, sys::FontSecondary);
        sys::canvas_draw_str(
            canvas,
            2,
            TEXT_Y[0],
            state.store.wallets[state.current].label.as_ptr(),
        );
        sys::canvas_draw_str(canvas, 2, TEXT_Y[1], c"Removes saved entry".as_ptr());
        sys::canvas_draw_str(canvas, 2, TEXT_Y[2], c"only. Funds unmoved.".as_ptr());
        draw_footer(canvas, c"OK: delete".as_ptr(), c"Back: keep".as_ptr());
    }
}

unsafe fn draw_import_list(canvas: *mut sys::Canvas, state: &AppState) {
    unsafe {
        draw_title(canvas, c"Import".as_ptr());

        if state.import_count == 0 {
            sys::canvas_set_font(canvas, sys::FontSecondary);
            sys::canvas_draw_str(canvas, 2, TEXT_Y[0], c"Inbox is empty.".as_ptr());
            sys::canvas_draw_str(canvas, 2, TEXT_Y[1], c"Copy an xpub .txt to".as_ptr());
            sys::canvas_draw_str(canvas, 2, TEXT_Y[2], c"bitcoin_receive_only/".as_ptr());
            draw_footer(canvas, c"inbox on SD".as_ptr(), c"Back".as_ptr());
            return;
        }

        let window_top = if state.import_sel >= MENU_ROWS {
            state.import_sel - MENU_ROWS + 1
        } else {
            0
        };
        let mut items: [*const c_char; MAX_IMPORT_FILES] = [c"".as_ptr(); MAX_IMPORT_FILES];
        for slot in 0..state.import_count {
            items[slot] = state.import_names[slot].as_ptr();
        }
        draw_menu_rows(
            canvas,
            &items[..state.import_count],
            state.import_sel,
            window_top,
        );
        draw_footer(canvas, c"OK: import".as_ptr(), c"Back".as_ptr());
    }
}

unsafe fn draw_settings(canvas: *mut sys::Canvas, state: &AppState) {
    unsafe {
        draw_title(canvas, c"Settings".as_ptr());

        let hide = if state.store.hide_xpub {
            c"Hide xpub: ON".as_ptr()
        } else {
            c"Hide xpub: OFF".as_ptr()
        };

        let mut wallets_buf = [0u8; LINE_W];
        let mut writer = ByteWriter::new(&mut wallets_buf);
        writer.push(b"Wallets: ");
        writer.push_u32(state.store.count as u32);
        writer.push(b"/");
        writer.push_u32(MAX_WALLETS as u32);
        let len = writer.len();
        let mut wallets_line: Line = FixedCString::new();
        wallets_line.set_bytes(&wallets_buf[..len]);

        let items = [
            hide,
            c"Type: BIP84 only".as_ptr(),
            c"Network: from key".as_ptr(),
            wallets_line.as_ptr(),
        ];
        draw_menu_rows(canvas, &items, state.settings_sel, 0);
        draw_footer(canvas, c"OK: toggle".as_ptr(), c"Back".as_ptr());
    }
}

unsafe fn draw_about(canvas: *mut sys::Canvas, state: &AppState) {
    const PAGES: [[&CStr; 3]; ABOUT_PAGES] = [
        [
            c"Bitcoin Receive Only",
            c"v0.1 - receive-only",
            c"address viewer.",
        ],
        [
            c"No seeds. No private",
            c"keys. No signing.",
            c"It cannot spend.",
        ],
        [
            c"xpubs are privacy-",
            c"sensitive: they show",
            c"all your addresses.",
        ],
        [
            c"Always verify the",
            c"first address in",
            c"your wallet app.",
        ],
    ];

    unsafe {
        draw_title(canvas, c"About".as_ptr());
        draw_page_dots(canvas, ABOUT_PAGES, state.about_page);

        sys::canvas_set_font(canvas, sys::FontSecondary);
        let page = &PAGES[state.about_page.min(ABOUT_PAGES - 1)];
        for (row, line) in page.iter().enumerate() {
            sys::canvas_draw_str(canvas, 2, TEXT_Y[row], line.as_ptr());
        }

        draw_footer(canvas, c"<>: page".as_ptr(), c"Back".as_ptr());
    }
}

unsafe fn draw_message(canvas: *mut sys::Canvas, state: &AppState) {
    unsafe {
        draw_title(canvas, c"Notice".as_ptr());
        sys::canvas_set_font(canvas, sys::FontSecondary);
        for (row, line) in state.msg_lines.iter().enumerate() {
            sys::canvas_draw_str(canvas, 2, MSG_Y[row], line.as_ptr());
        }
        draw_footer(canvas, c"OK: continue".as_ptr(), c"".as_ptr());
    }
}
