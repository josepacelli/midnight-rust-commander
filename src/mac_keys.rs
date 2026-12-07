//! Captura nativa da tecla Insert no macOS via AppKit (`NSEvent`).
//!
//! Cobre todas as formas como teclados no macOS emitem o botão `Insert`:
//! - `FlagsChanged` com `NSEventModifierFlags::Help` (`1 << 22`) ou `keyCode == 0x72`
//! - Toque isolado na tecla `ins / fn` do bloco de navegação (`keyCode == 0x3F`, `FlagsChanged`)
//!   em teclados Apple Magic Keyboard, Logitech MX Keys, Keychron etc.
//! - `KeyDown` com `keyCode == 0x72` (`Insert` / `Help` em teclados externos USB/Bluetooth)
//! - Caractere especial `NSInsertFunctionKey` (`\u{F727}`) ou `NSHelpFunctionKey` (`\u{F746}`)
//! - `KeyDown` com `keyCode == 0x69` (`F13`) ou `0x47` (`Clear` no teclado numérico)
//! - `KeyDown` com `keyCode == 0x4c` (`Fn + Return` no MacBook / `KeypadEnter`)
//! - `KeyDown` com `keyCode == 0x52` (`0 / Ins` no teclado numérico quando a linha de comando está vazia)

use eframe::egui;
use std::ptr::NonNull;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::Instant;

static PANELS_OPEN: AtomicBool = AtomicBool::new(false);
static CMDLINE_EMPTY: AtomicBool = AtomicBool::new(true);
static PENDING_INSERTS: AtomicUsize = AtomicUsize::new(0);

static HELP_MOD_WAS_DOWN: AtomicBool = AtomicBool::new(false);
static FN_TAP_ARMED_MS: AtomicU64 = AtomicU64::new(0);
static LAST_EMIT_MS: AtomicU64 = AtomicU64::new(0);

fn monotonic_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    let t0 = START.get_or_init(Instant::now);
    t0.elapsed().as_millis() as u64 + 1
}

fn emit_insert(ctx: &egui::Context) {
    let now = monotonic_ms();
    let prev = LAST_EMIT_MS.load(Ordering::Relaxed);
    // Evita duplo disparo quando o mesmo toque físico gera FlagsChanged + KeyDown juntos
    if prev != 0 && now.saturating_sub(prev) < 45 {
        return;
    }
    LAST_EMIT_MS.store(now, Ordering::Relaxed);
    PENDING_INSERTS.fetch_add(1, Ordering::AcqRel);
    ctx.request_repaint();
}

struct MonitorKeepAlive {
    _monitor: Option<objc2::rc::Retained<objc2::runtime::AnyObject>>,
    _block: block2::RcBlock<dyn Fn(NonNull<objc2_app_kit::NSEvent>) -> *mut objc2_app_kit::NSEvent>,
}

unsafe impl Send for MonitorKeepAlive {}
unsafe impl Sync for MonitorKeepAlive {}

static INSTALLED: OnceLock<MonitorKeepAlive> = OnceLock::new();

pub fn set_panels_state(panels_open: bool, cmdline_empty: bool) {
    PANELS_OPEN.store(panels_open, Ordering::Relaxed);
    CMDLINE_EMPTY.store(cmdline_empty, Ordering::Relaxed);
    if !panels_open {
        FN_TAP_ARMED_MS.store(0, Ordering::Relaxed);
    }
}

pub fn take_pending_inserts() -> usize {
    PENDING_INSERTS.swap(0, Ordering::AcqRel)
}

pub fn install_monitor(ctx: egui::Context) {
    INSTALLED.get_or_init(move || {
        use objc2_app_kit::{NSEvent, NSEventMask, NSEventModifierFlags, NSEventType};

        let block = block2::RcBlock::new(move |ev_ptr: NonNull<NSEvent>| -> *mut objc2_app_kit::NSEvent {
            let ev = unsafe { ev_ptr.as_ref() };
            let ev_type = ev.r#type();
            let key_code = ev.keyCode();
            let flags = ev.modifierFlags();

            if !PANELS_OPEN.load(Ordering::Relaxed) {
                FN_TAP_ARMED_MS.store(0, Ordering::Relaxed);
                return ev_ptr.as_ptr();
            }

            if ev_type == NSEventType::FlagsChanged {
                // 1. Tecla Insert tratada pelo macOS como modificador (Help 1<<22 ou keyCode 0x72)
                let help_down = flags.contains(NSEventModifierFlags::Help)
                    || (key_code == 0x72 && flags.contains(NSEventModifierFlags::Function));
                let prev_help = HELP_MOD_WAS_DOWN.swap(help_down, Ordering::Relaxed);
                if help_down && !prev_help {
                    FN_TAP_ARMED_MS.store(0, Ordering::Relaxed);
                    emit_insert(&ctx);
                    return ev_ptr.as_ptr();
                }

                // 2. Tecla física `ins / fn` (keyCode 0x3F) tocada sozinha sem outra tecla
                let other_mods = flags.intersects(
                    NSEventModifierFlags::Command
                        | NSEventModifierFlags::Control
                        | NSEventModifierFlags::Option
                        | NSEventModifierFlags::Shift,
                );
                if other_mods {
                    FN_TAP_ARMED_MS.store(0, Ordering::Relaxed);
                } else if key_code == 0x3F {
                    let fn_down = flags.contains(NSEventModifierFlags::Function);
                    if fn_down {
                        FN_TAP_ARMED_MS.store(monotonic_ms(), Ordering::Relaxed);
                    } else {
                        let armed = FN_TAP_ARMED_MS.swap(0, Ordering::Relaxed);
                        if armed != 0 && monotonic_ms().saturating_sub(armed) <= 450 {
                            emit_insert(&ctx);
                        }
                    }
                }
                return ev_ptr.as_ptr();
            }

            if ev_type == NSEventType::KeyDown {
                // Qualquer outra tecla pressionada cancela o toque isolado de `fn`
                FN_TAP_ARMED_MS.store(0, Ordering::Relaxed);

                let has_cmd = flags.contains(NSEventModifierFlags::Command);
                if has_cmd {
                    return ev_ptr.as_ptr();
                }

                let chars_ign = ev
                    .charactersIgnoringModifiers()
                    .map(|s| s.to_string())
                    .unwrap_or_default();

                let is_special_insert = chars_ign
                    .chars()
                    .any(|c| c == '\u{F727}' || c == '\u{F746}');

                // Insert explícito (0x72 / \u{F727} / \u{F746}) funciona independente de flags Help/Fn/Option/Shift
                if is_special_insert || key_code == 0x72 {
                    emit_insert(&ctx);
                    return std::ptr::null_mut();
                }

                let has_ctrl = flags.contains(NSEventModifierFlags::Control);
                let has_opt = flags.contains(NSEventModifierFlags::Option);
                if has_ctrl || has_opt {
                    return ev_ptr.as_ptr();
                }

                // 0x69 = F13 (Insert em vários teclados PC no Mac)
                // 0x47 = Clear (topo esquerdo do numérico Apple)
                // 0x4c = Fn + Return no MacBook (KeypadEnter)
                // 0x52 = 0 / Ins no teclado numérico (quando linha de comando vazia)
                let cmd_empty = CMDLINE_EMPTY.load(Ordering::Relaxed);
                let is_alt_insert = key_code == 0x69
                    || key_code == 0x47
                    || key_code == 0x4c
                    || (key_code == 0x52 && cmd_empty);

                if is_alt_insert {
                    emit_insert(&ctx);
                    return std::ptr::null_mut();
                }
            }

            ev_ptr.as_ptr()
        });

        let mask = NSEventMask::KeyDown | NSEventMask::FlagsChanged;
        let monitor = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &block) };

        MonitorKeepAlive {
            _monitor: monitor,
            _block: block,
        }
    });
}
