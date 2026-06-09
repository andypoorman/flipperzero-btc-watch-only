//! Phase 2 tracer flow for Bitcoin Receive Only.
//! Loads a payload from SD, previews the file, then displays the loaded text
//! and QR without introducing menu architecture yet.

#![no_main]
#![no_std]

extern crate flipperzero_rt;

use core::cell::UnsafeCell;
use core::ffi::{CStr, c_char, c_void};
use core::mem::{self, MaybeUninit};
use core::ptr;
use core::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use flipperzero::info;
use flipperzero::storage;
use flipperzero_rt::{entry, manifest};
use flipperzero_sys as sys;
use flipperzero_sys::furi::UnsafeRecord;
use qrcodegen_no_heap::{QrCode, QrCodeEcc, Version};
use bitcoin_receive_only::{
    FixedCString, LoadStatus, PayloadKind, Screen, TracerData, PREVIEW_LINE_BUF, SCREEN_COUNT,
    SCREEN_LINE_COUNT,
};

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

static CURRENT_SCREEN: AtomicU8 = AtomicU8::new(Screen::FilePreview as u8);
static QR_ZOOMED: AtomicBool = AtomicBool::new(false);
const TRACER_PATH: &CStr = c"/ext/apps_data/bitcoin_receive_only/inbox/tracer.txt";
const QR_MARGIN_NORMAL: i32 = 2;
const QR_MARGIN_ZOOM: i32 = 0;

struct QrBuffers {
    temp: [u8; Version::MAX.buffer_len()],
    out: [u8; Version::MAX.buffer_len()],
}

struct GlobalQrBuffers(UnsafeCell<QrBuffers>);
struct GlobalTracerData(UnsafeCell<TracerData>);

unsafe impl Sync for GlobalQrBuffers {}
unsafe impl Sync for GlobalTracerData {}

static QR_BUFFERS: GlobalQrBuffers = GlobalQrBuffers(UnsafeCell::new(QrBuffers {
    temp: [0; Version::MAX.buffer_len()],
    out: [0; Version::MAX.buffer_len()],
}));

static TRACER_DATA: GlobalTracerData = GlobalTracerData(UnsafeCell::new(TracerData::new()));

extern "C" fn draw_callback(canvas: *mut sys::Canvas, _ctx: *mut c_void) {
    unsafe {
        sys::canvas_clear(canvas);

        let screen = Screen::from_u8(CURRENT_SCREEN.load(Ordering::Relaxed));
        let data = &*TRACER_DATA.0.get();

        match screen {
            Screen::FilePreview => draw_file_preview_screen(canvas, data),
            Screen::PayloadText => draw_payload_text_screen(canvas, data),
            Screen::PayloadQr => draw_payload_qr_screen(canvas, data),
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
    info!("Bitcoin Receive Only tracer starting");
    reload_tracer_data();

    unsafe {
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
                    match event.key {
                        sys::InputKeyLeft => {
                            let current = Screen::from_u8(CURRENT_SCREEN.load(Ordering::Relaxed));
                            CURRENT_SCREEN.store(current.previous().as_u8(), Ordering::Relaxed);
                            QR_ZOOMED.store(false, Ordering::Relaxed);
                        }
                        sys::InputKeyRight => {
                            let current = Screen::from_u8(CURRENT_SCREEN.load(Ordering::Relaxed));
                            CURRENT_SCREEN.store(current.next().as_u8(), Ordering::Relaxed);
                            QR_ZOOMED.store(false, Ordering::Relaxed);
                        }
                        sys::InputKeyOk => {
                            let screen = Screen::from_u8(CURRENT_SCREEN.load(Ordering::Relaxed));
                            let status = (&*TRACER_DATA.0.get()).status;
                            if screen == Screen::PayloadQr && status == LoadStatus::Ready {
                                let zoomed = !QR_ZOOMED.load(Ordering::Relaxed);
                                QR_ZOOMED.store(zoomed, Ordering::Relaxed);
                            } else {
                                reload_tracer_data();
                                QR_ZOOMED.store(false, Ordering::Relaxed);
                            }
                        }
                        sys::InputKeyBack => running = false,
                        _ => {}
                    }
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

fn reload_tracer_data() {
    let mut next = match storage::read_to_string(TRACER_PATH) {
        Ok(contents) => {
            info!("loaded tracer file bytes={}", contents.len());
            TracerData::from_bytes(contents.to_bytes())
        }
        Err(error) => {
            info!("tracer load failed: {}", error);
            match error {
                flipperzero::io::Error::NotExists => TracerData::missing_file(),
                _ => TracerData::io_error(),
            }
        }
    };

    next.apply_xpub_derivation();

    unsafe {
        *TRACER_DATA.0.get() = next;
    }
}

fn draw_file_preview_screen(canvas: *mut sys::Canvas, data: &TracerData) {
    unsafe {
        draw_title(canvas, c"Tracer file".as_ptr());
        draw_lines(canvas, &data.preview);
        draw_footer(canvas, c"OK: reload".as_ptr(), c"Back: exit".as_ptr());
        draw_page_indicator(canvas);
    }
}

fn draw_payload_text_screen(canvas: *mut sys::Canvas, data: &TracerData) {
    unsafe {
        let mut lines = [FixedCString::new(), FixedCString::new(), FixedCString::new()];
        draw_title(canvas, payload_text_title(data.payload_kind));

        if data.status == LoadStatus::Ready || data.status == LoadStatus::PayloadTooLong {
            data.fill_payload_lines(&mut lines);
            draw_lines(canvas, &lines);
        } else {
            draw_lines(canvas, &data.preview);
        }

        draw_footer(canvas, c"OK: reload".as_ptr(), c"Back: exit".as_ptr());
        draw_page_indicator(canvas);
    }
}

fn draw_payload_qr_screen(canvas: *mut sys::Canvas, data: &TracerData) {
    unsafe {
        if data.status != LoadStatus::Ready {
            draw_title(canvas, c"Payload QR".as_ptr());
            draw_lines(canvas, &data.preview);
            draw_footer(canvas, c"OK: reload".as_ptr(), c"Back: exit".as_ptr());
            draw_page_indicator(canvas);
            return;
        }

        let zoomed = QR_ZOOMED.load(Ordering::Relaxed);
        if !zoomed {
            draw_title(canvas, payload_qr_title(data.payload_kind));
        }

        let buffers = &mut *QR_BUFFERS.0.get();
        match QrCode::encode_text(
            data.payload.as_str(),
            &mut buffers.temp,
            &mut buffers.out,
            qr_ecc(data.payload_kind),
            Version::MIN,
            Version::MAX,
            None,
            true,
        ) {
            Ok(qr) => {
                draw_qr_matrix(canvas, &qr, zoomed);
                if zoomed {
                    draw_zoom_badge(canvas);
                } else {
                    draw_footer(canvas, c"OK: zoom".as_ptr(), c"Back: exit".as_ptr());
                    draw_page_indicator(canvas);
                }
            }
            Err(_) => {
                draw_title(canvas, c"Payload QR".as_ptr());
                let mut error_lines: [FixedCString<PREVIEW_LINE_BUF>; SCREEN_LINE_COUNT] =
                    [FixedCString::new(), FixedCString::new(), FixedCString::new()];
                error_lines[0].set_str("QR encode failed");
                error_lines[1].set_str("Payload too dense");
                error_lines[2].set_str("Try shorter input");
                draw_lines(canvas, &error_lines);
                draw_footer(canvas, c"OK: reload".as_ptr(), c"Back: exit".as_ptr());
                draw_page_indicator(canvas);
            }
        }
    }
}

unsafe fn draw_title(canvas: *mut sys::Canvas, title: *const c_char) {
    unsafe {
        sys::canvas_set_font(canvas, sys::FontPrimary);
        sys::canvas_draw_str(canvas, 2, 10, title);
    }
}

unsafe fn draw_lines<const N: usize>(
    canvas: *mut sys::Canvas,
    lines: &[FixedCString<N>; SCREEN_LINE_COUNT],
) {
    const Y_POSITIONS: [i32; SCREEN_LINE_COUNT] = [24, 36, 48];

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

unsafe fn draw_page_indicator(canvas: *mut sys::Canvas) {
    let index = Screen::from_u8(CURRENT_SCREEN.load(Ordering::Relaxed)).index();

    for slot in 0..SCREEN_COUNT {
        let x = 105 + (slot as i32 * 5);
        if slot == index {
            unsafe { sys::canvas_draw_box(canvas, x, 2, 3, 3) };
        } else {
            unsafe { sys::canvas_draw_frame(canvas, x, 2, 3, 3) };
        }
    }
}

unsafe fn draw_qr_matrix(canvas: *mut sys::Canvas, qr: &QrCode, zoomed: bool) {
    let qr_size = qr.size() as i32;
    let margin = if zoomed {
        QR_MARGIN_ZOOM
    } else {
        QR_MARGIN_NORMAL
    };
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

unsafe fn draw_zoom_badge(canvas: *mut sys::Canvas) {
    unsafe {
        sys::canvas_draw_box(canvas, 0, 0, 24, 9);
        sys::canvas_set_color(canvas, sys::ColorWhite);
        sys::canvas_set_font(canvas, sys::FontSecondary);
        sys::canvas_draw_str(canvas, 2, 7, c"ZOOM".as_ptr());
        sys::canvas_set_color(canvas, sys::ColorBlack);
    }
}

fn payload_text_title(kind: PayloadKind) -> *const c_char {
    match kind {
        PayloadKind::Bip21 => c"BIP21 text".as_ptr(),
        PayloadKind::Xpub => c"Xpub text".as_ptr(),
        PayloadKind::Descriptor => c"Desc text".as_ptr(),
        _ => c"Payload text".as_ptr(),
    }
}

fn payload_qr_title(kind: PayloadKind) -> *const c_char {
    match kind {
        PayloadKind::Bip21 => c"BIP21 QR".as_ptr(),
        _ => c"Payload QR".as_ptr(),
    }
}

fn qr_ecc(kind: PayloadKind) -> QrCodeEcc {
    match kind {
        PayloadKind::Bip21 => QrCodeEcc::Low,
        _ => QrCodeEcc::Medium,
    }
}
