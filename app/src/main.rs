//! Phase 4 storage and import plumbing for Bitcoin Receive Only.
//! Creates app folders, loads wallets.json, scans the inbox, and persists
//! placeholder imported entries and used-state toggles.

#![no_main]
#![no_std]

extern crate flipperzero_rt;

use core::cell::UnsafeCell;
use core::ffi::{CStr, c_char, c_void};
use core::mem::{self, MaybeUninit};
use core::ptr;

use bitcoin_receive_only::{
    AppScreen, AppState, FixedCString, HOME_ITEMS, InboxList, ImportError, MENU_LINE_COUNT,
    MAX_INBOX_FILES, PREVIEW_LINE_BUF, WalletRecord, WalletStore, parse_wallets_json,
    serialize_wallets_json,
};
use flipperzero::furi::string::FuriString;
use flipperzero::io::Write;
use flipperzero::storage::{self, File, Storage};
use flipperzero_rt::{entry, manifest};
use flipperzero_sys as sys;
use flipperzero_sys::furi::UnsafeRecord;

manifest!(
    name = "Bitcoin Receive",
    app_version = 1,
    has_icon = true,
    icon = "rustacean-10x10.icon",
);

entry!(main);

const APP_ROOT: &CStr = c"/ext/apps_data/bitcoin_receive_only";
const APP_INBOX: &CStr = c"/ext/apps_data/bitcoin_receive_only/inbox";
const APP_BALANCES: &CStr = c"/ext/apps_data/bitcoin_receive_only/balances";
const WALLETS_JSON: &CStr = c"/ext/apps_data/bitcoin_receive_only/wallets.json";

struct AppModel {
    nav: AppState,
    wallets: WalletStore,
    inbox: InboxList,
    status: [FixedCString<PREVIEW_LINE_BUF>; 2],
}

impl AppModel {
    const fn new() -> Self {
        Self {
            nav: AppState::new(),
            wallets: WalletStore::new(),
            inbox: InboxList::new(),
            status: [FixedCString::new(), FixedCString::new()],
        }
    }

    fn set_status(&mut self, line1: &str, line2: &str) {
        self.status[0].set_str(line1);
        self.status[1].set_str(line2);
    }
}

struct GlobalAppModel(UnsafeCell<AppModel>);

unsafe impl Sync for GlobalAppModel {}

static APP_MODEL: GlobalAppModel = GlobalAppModel(UnsafeCell::new(AppModel::new()));

extern "C" fn draw_callback(canvas: *mut sys::Canvas, _ctx: *mut c_void) {
    unsafe {
        sys::canvas_clear(canvas);

        let model = &*APP_MODEL.0.get();
        match model.nav.screen {
            AppScreen::Home => draw_home_screen(canvas, model),
            AppScreen::Wallets => draw_wallets_screen(canvas, model),
            AppScreen::WalletDetail => draw_wallet_detail_screen(canvas, model),
            AppScreen::Import => draw_import_screen(canvas, model),
            AppScreen::Settings => draw_settings_screen(canvas),
            AppScreen::About => draw_about_screen(canvas),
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
    unsafe {
        let model = &mut *APP_MODEL.0.get();
        refresh_storage_state(model);

        let event_queue = sys::furi_message_queue_alloc(8, mem::size_of::<sys::InputEvent>() as u32)
            as *mut sys::FuriMessageQueue;
        let view_port = sys::view_port_alloc();

        sys::view_port_draw_callback_set(view_port, Some(draw_callback), ptr::null_mut());
        sys::view_port_input_callback_set(
            view_port,
            Some(input_callback),
            event_queue.cast(),
        );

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
                if event.type_ == sys::InputTypePress || event.type_ == sys::InputTypeRepeat {
                    let model = &mut *APP_MODEL.0.get();
                    match event.key {
                        sys::InputKeyUp => model
                            .nav
                            .move_up(model.wallets.count, model.inbox.count),
                        sys::InputKeyDown => model
                            .nav
                            .move_down(model.wallets.count, model.inbox.count),
                        sys::InputKeyOk => handle_ok(model),
                        sys::InputKeyBack => running = !model.nav.back(),
                        _ => {}
                    }
                    clamp_selections(model);
                    sys::view_port_update(view_port);
                }
            }
        }

        sys::view_port_enabled_set(view_port, false);
        sys::gui_remove_view_port(gui.as_ptr(), view_port);
        sys::view_port_free(view_port);
        sys::furi_message_queue_free(event_queue);
    }

    0
}

fn handle_ok(model: &mut AppModel) {
    match model.nav.screen {
        AppScreen::Import => import_selected_file(model),
        AppScreen::WalletDetail => toggle_used(model),
        AppScreen::Home => {
            if model.nav.home_selected == 1 {
                model.inbox = scan_inbox();
                model.nav.import_selected = model.inbox.clamp_selection(model.nav.import_selected);
            }
            model.nav.activate();
        }
        _ => model.nav.activate(),
    }
}

fn refresh_storage_state(model: &mut AppModel) {
    ensure_directories();
    model.wallets = load_wallet_store();
    model.inbox = InboxList::new();
    clamp_selections(model);

    if model.wallets.count == 0 {
        model.set_status("No saved wallets", "Import from inbox");
    } else {
        model.set_status("Storage loaded", "Ready");
    }
}

fn clamp_selections(model: &mut AppModel) {
    model.nav.wallets_selected = model.wallets.clamp_selection(model.nav.wallets_selected);
    model.nav.import_selected = model.inbox.clamp_selection(model.nav.import_selected);
}

fn ensure_directories() {
    let storage = Storage::open();
    ensure_dir(&storage, APP_ROOT);
    ensure_dir(&storage, APP_INBOX);
    ensure_dir(&storage, APP_BALANCES);
}

fn ensure_dir(storage: &Storage, path: &CStr) {
    unsafe {
        if !sys::storage_dir_exists(storage.as_ptr(), path.as_ptr()) {
            let _ = sys::storage_common_mkdir(storage.as_ptr(), path.as_ptr());
        }
    }
}

fn load_wallet_store() -> WalletStore {
    match storage::read_to_string(WALLETS_JSON) {
        Ok(contents) => parse_wallets_json(contents.to_bytes()),
        Err(_) => WalletStore::new(),
    }
}

fn save_wallet_store(store: &WalletStore) -> bool {
    let json = serialize_wallets_json(store);
    match File::create(WALLETS_JSON) {
        Ok(mut file) => file.write_all(json.as_str().as_bytes()).is_ok(),
        Err(_) => false,
    }
}

fn scan_inbox() -> InboxList {
    let storage = Storage::open();
    let mut list = InboxList::new();

    unsafe {
        let dir = sys::storage_file_alloc(storage.as_ptr());
        if sys::storage_dir_open(dir, APP_INBOX.as_ptr()) {
            loop {
                let mut info = MaybeUninit::<sys::FileInfo>::uninit();
                let mut name = [0 as c_char; 64];
                if !sys::storage_dir_read(
                    dir,
                    info.as_mut_ptr(),
                    name.as_mut_ptr(),
                    name.len() as u16,
                ) {
                    break;
                }

                if sys::file_info_is_dir(info.as_ptr()) {
                    continue;
                }

                let file_name = CStr::from_ptr(name.as_ptr()).to_str().unwrap_or("");
                if !file_name.is_empty() {
                    list.push_name(file_name);
                }
                if list.count >= MAX_INBOX_FILES {
                    break;
                }
            }
            let _ = sys::storage_dir_close(dir);
        }
        sys::storage_file_free(dir);
    }

    list
}

fn import_selected_file(model: &mut AppModel) {
    let Some(entry) = model.inbox.get(model.nav.import_selected) else {
        model.set_status("Inbox empty", "Add txt file");
        return;
    };

    let mut path = FuriString::from("/ext/apps_data/bitcoin_receive_only/inbox/");
    path.push_str(entry.name.as_str());

    let imported = match storage::read_to_string(&path) {
        Ok(contents) => WalletRecord::from_import(entry.name.as_str(), contents.to_bytes()),
        Err(_) => Err(ImportError::Io),
    };

    match imported {
        Ok(record) => {
            if model.wallets.push(record).is_ok() && save_wallet_store(&model.wallets) {
                model.nav.screen = AppScreen::Wallets;
                model.nav.wallets_selected = model.wallets.count.saturating_sub(1);
                model.set_status("Import OK", "Saved to json");
            } else {
                model.set_status("Import failed", "Store full/save");
            }
        }
        Err(ImportError::Empty) => model.set_status("Import failed", "File empty"),
        Err(ImportError::PayloadTooLong) => model.set_status("Import failed", "Payload long"),
        Err(ImportError::StoreFull) => model.set_status("Import failed", "Store full"),
        Err(ImportError::Io) => model.set_status("Import failed", "Read error"),
    }
}

fn toggle_used(model: &mut AppModel) {
    let selected = model.nav.wallets_selected;
    if let Some(wallet) = model.wallets.get_mut(selected) {
        wallet.used = !wallet.used;
    }

    let used = model
        .wallets
        .get(selected)
        .map(|wallet| wallet.used)
        .unwrap_or(false);

    if save_wallet_store(&model.wallets) {
        model.set_status(
            if used { "Marked used" } else { "Marked unused" },
            "Saved to json",
        );
    } else {
        model.set_status("Save failed", "used flag");
    }
}

fn draw_home_screen(canvas: *mut sys::Canvas, model: &AppModel) {
    let mut lines = blank_lines();
    fill_menu_lines(&mut lines, &HOME_ITEMS, model.nav.home_selected);

    unsafe {
        draw_title(canvas, c"Home".as_ptr());
        draw_menu_lines(canvas, &lines);
        draw_footer(canvas, model.status[0].as_ptr(), model.status[1].as_ptr());
    }
}

fn draw_wallets_screen(canvas: *mut sys::Canvas, model: &AppModel) {
    let mut lines = blank_lines();
    if model.wallets.count == 0 {
        lines[0].set_str("No saved wallets");
        lines[1].set_str("Use Import first");
    } else {
        fill_wallet_lines(&mut lines, model);
    }

    unsafe {
        draw_title(canvas, c"Wallets".as_ptr());
        draw_menu_lines(canvas, &lines);
        draw_footer(canvas, c"OK: detail".as_ptr(), c"Back: home".as_ptr());
    }
}

fn draw_wallet_detail_screen(canvas: *mut sys::Canvas, model: &AppModel) {
    let mut lines = blank_lines();

    if let Some(wallet) = model.wallets.get(model.nav.wallets_selected) {
        lines[0].set_str(wallet.payload_kind.as_str());
        let mut source = FixedCString::<PREVIEW_LINE_BUF>::new();
        source.set_str("Src: ");
        source.append_str(wallet.source.as_str());
        lines[1] = source;
        lines[2].set_str(if wallet.used { "Used: yes" } else { "Used: no" });
        lines[3].set_bytes(&wallet.payload.as_str().as_bytes()[..wallet.payload.as_str().len().min(20)]);

        unsafe {
            draw_title_from_str(canvas, wallet.label.as_str());
            draw_menu_lines(canvas, &lines);
            draw_footer(canvas, c"OK: toggle used".as_ptr(), c"Back: wallets".as_ptr());
        }
    } else {
        lines[0].set_str("No wallet selected");
        unsafe {
            draw_title(canvas, c"Wallet".as_ptr());
            draw_menu_lines(canvas, &lines);
            draw_footer(canvas, c"Import first".as_ptr(), c"Back: wallets".as_ptr());
        }
    }
}

fn draw_import_screen(canvas: *mut sys::Canvas, model: &AppModel) {
    let mut lines = blank_lines();

    if model.inbox.count == 0 {
        lines[0].set_str("Inbox empty");
        lines[1].set_str("Drop txt file");
        lines[2].set_str("in inbox dir");
    } else {
        fill_inbox_lines(&mut lines, model);
    }

    unsafe {
        draw_title(canvas, c"Import".as_ptr());
        draw_menu_lines(canvas, &lines);
        draw_footer(canvas, c"OK: import".as_ptr(), c"Back: home".as_ptr());
    }
}

fn draw_settings_screen(canvas: *mut sys::Canvas) {
    let mut lines = blank_lines();
    lines[0].set_str("Storage root ready");
    lines[1].set_str("wallets.json live");
    lines[2].set_str("Inbox scan live");
    lines[3].set_str("Config later");

    unsafe {
        draw_title(canvas, c"Settings".as_ptr());
        draw_menu_lines(canvas, &lines);
        draw_footer(canvas, c"Plumbing only".as_ptr(), c"Back: home".as_ptr());
    }
}

fn draw_about_screen(canvas: *mut sys::Canvas) {
    let mut lines = blank_lines();
    lines[0].set_str("Receive-only app");
    lines[1].set_str("Phase 4 plumbing");
    lines[2].set_str("No signing/no keys");
    lines[3].set_str("Storage on SD");

    unsafe {
        draw_title(canvas, c"About".as_ptr());
        draw_menu_lines(canvas, &lines);
        draw_footer(canvas, c"Prototype".as_ptr(), c"Back: home".as_ptr());
    }
}

fn blank_lines() -> [FixedCString<PREVIEW_LINE_BUF>; MENU_LINE_COUNT] {
    [FixedCString::new(), FixedCString::new(), FixedCString::new(), FixedCString::new()]
}

fn fill_menu_lines<const N: usize>(
    lines: &mut [FixedCString<PREVIEW_LINE_BUF>; MENU_LINE_COUNT],
    items: &[&str; N],
    selected: usize,
) {
    for (index, line) in lines.iter_mut().enumerate() {
        if index < N {
            line.set_str(if index == selected { "> " } else { "  " });
            line.append_str(items[index]);
        } else {
            line.clear();
        }
    }
}

fn fill_wallet_lines(lines: &mut [FixedCString<PREVIEW_LINE_BUF>; MENU_LINE_COUNT], model: &AppModel) {
    let start = selection_window_start(model.nav.wallets_selected, model.wallets.count);
    for (slot, line) in lines.iter_mut().enumerate() {
        let index = start + slot;
        if let Some(wallet) = model.wallets.get(index) {
            line.set_str(if index == model.nav.wallets_selected { "> " } else { "  " });
            line.append_str(wallet.label.as_str());
            if wallet.used {
                line.append_str(" *");
            }
        } else {
            line.clear();
        }
    }
}

fn fill_inbox_lines(lines: &mut [FixedCString<PREVIEW_LINE_BUF>; MENU_LINE_COUNT], model: &AppModel) {
    let start = selection_window_start(model.nav.import_selected, model.inbox.count);
    for (slot, line) in lines.iter_mut().enumerate() {
        let index = start + slot;
        if let Some(entry) = model.inbox.get(index) {
            line.set_str(if index == model.nav.import_selected { "> " } else { "  " });
            line.append_str(entry.name.as_str());
        } else {
            line.clear();
        }
    }
}

fn selection_window_start(selected: usize, count: usize) -> usize {
    if count <= MENU_LINE_COUNT {
        0
    } else if selected + 1 <= MENU_LINE_COUNT {
        0
    } else {
        (selected + 1 - MENU_LINE_COUNT).min(count - MENU_LINE_COUNT)
    }
}

unsafe fn draw_title(canvas: *mut sys::Canvas, title: *const c_char) {
    unsafe {
        sys::canvas_set_font(canvas, sys::FontPrimary);
        sys::canvas_draw_str(canvas, 2, 10, title);
    }
}

fn draw_title_from_str(canvas: *mut sys::Canvas, title: &str) {
    let mut buffer = FixedCString::<PREVIEW_LINE_BUF>::new();
    buffer.set_str(title);
    unsafe { draw_title(canvas, buffer.as_ptr()) };
}

unsafe fn draw_menu_lines(
    canvas: *mut sys::Canvas,
    lines: &[FixedCString<PREVIEW_LINE_BUF>; MENU_LINE_COUNT],
) {
    const Y_POSITIONS: [i32; MENU_LINE_COUNT] = [18, 28, 38, 48];
    unsafe {
        sys::canvas_set_font(canvas, sys::FontSecondary);
        for (index, line) in lines.iter().enumerate() {
            sys::canvas_draw_str(canvas, 2, Y_POSITIONS[index], line.as_ptr());
        }
    }
}

unsafe fn draw_footer(canvas: *mut sys::Canvas, left: *const c_char, right: *const c_char) {
    unsafe {
        sys::canvas_draw_line(canvas, 0, 54, 127, 54);
        sys::canvas_draw_str(canvas, 2, 63, left);
        sys::canvas_draw_str(canvas, 76, 63, right);
    }
}
