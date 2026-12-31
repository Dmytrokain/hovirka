//! macOS: an event tap for the keys and clicks, `CGEvent` for typing, and AppKit for the label.
//! The menu bar icon, its panel, the setup and the settings are native SwiftUI windows in `macos_ui`, which `macos_bridge` serves.
//! Seeing the keys and typing need the Accessibility permission, which the user gives in System Settings,
//! and hearing needs the microphone's. The settings window asks for both, and opens whenever one is missing.

use std::cell::OnceCell;
use std::ffi::c_void;
use std::path::PathBuf;
use std::process::Command;
use std::ptr::{NonNull, null, null_mut};
use std::sync::Mutex;
use std::sync::atomic::{AtomicPtr, Ordering::Relaxed};
use std::sync::mpsc::channel;
use std::time::Duration;

use dispatch2::DispatchQueue;
use objc2::rc::{Retained, autoreleasepool};
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_application_services::{AXIsProcessTrustedWithOptions, kAXTrustedCheckOptionPrompt};
use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};
use objc2_core_foundation::{CFBoolean, CFData, CFDictionary, CFMachPort, CFNumber, CFRetained, CFRunLoop, CFString, CFType, kCFRunLoopCommonModes};
use objc2_core_graphics::*;
use objc2_quartz_core::CATransaction;
use objc2_foundation::{NSLocale, NSPoint, NSRect, NSSize};

use super::text::Text;
use super::{APP, Access, Need, Permission, Recorded, Recording, single};
use crate::controller;
use crate::settings::{self, NEWS};

#[path = "macos_bridge.rs"]
mod bridge;
use crate::label::{Frame, Mask, Place, Screen, position};
pub use single::quit_running;

/// Marks our own simulated key presses, so the event tap ignores them.
const MAGIC: i64 = 0x7A5D_1C7A;

/// Regular and bold, for the settings window.
pub const UI_FONTS: (&str, &str) = ("/System/Library/Fonts/SFNS.ttf", "/System/Library/Fonts/SFNS.ttf");

struct Ui {
    panel: Retained<NSPanel>,
}

thread_local!(static UI: OnceCell<Ui> = const { OnceCell::new() });
static TAP: AtomicPtr<CFMachPort> = AtomicPtr::new(null_mut());
/// Set while a hotkey is being chosen.
static RECORDED: Mutex<Option<Recorded>> = Mutex::new(None);

pub fn run(first_run: bool) -> Result<(), String> {
    if !single::start(|| on_main(|_| quit()))? {
        return Ok(());
    }
    let mtm = MainThreadMarker::new().ok_or("not on the main thread")?;
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    UI.with(|u| _ = u.set(Ui::new(mtm)));
    controller::start();
    let listening = listen();
    if !listening {
        // Start listening as soon as the permission is given in System Settings.
        std::thread::spawn(|| {
            while !trusted(false) {
                std::thread::sleep(Duration::from_secs(1));
            }
            on_main(|_| _ = listen());
        });
    }
    unsafe { bridge::tad_ui_start() };
    let news = news(first_run);
    if news {
        bridge::updated();
        unsafe { bridge::tad_ui_open_news() };
    }
    // The setup asks for what's missing, and gets the languages ready.
    if first_run || !(listening && super::all_permitted()) {
        unsafe { bridge::tad_ui_open_setup() };
    }
    app.run();
    Ok(())
}

/// Whether to show what's new: once after an update. A new user has seen nothing older, so is just marked as told.
fn news(first_run: bool) -> bool {
    let mut s = settings::get();
    let news = s.has_news(env!("CARGO_PKG_VERSION"));
    if !(news || first_run) {
        return false;
    }
    s.seen = NEWS.into();
    if let Err(e) = settings::set(s) {
        message(&format!("Can't save the settings: {e}"));
    }
    news && !first_run
}

fn quit() {
    single::exit()
}

fn on_main(f: impl FnOnce(MainThreadMarker) + Send + 'static) {
    DispatchQueue::main().exec_async(move || f(MainThreadMarker::new().unwrap()));
}

/// Whether we have the Accessibility permission. `ask`: show the system's request if not.
fn trusted(ask: bool) -> bool {
    unsafe {
        let options = CFDictionary::from_slices(&[kAXTrustedCheckOptionPrompt], &[CFBoolean::new(ask)]);
        AXIsProcessTrustedWithOptions(Some(options.as_opaque()))
    }
}

// ---- Permissions ----

fn microphone() -> AVAuthorizationStatus {
    unsafe { AVMediaTypeAudio.map_or(AVAuthorizationStatus::Authorized, |t| AVCaptureDevice::authorizationStatusForMediaType(t)) }
}

pub fn permissions() -> Vec<Permission> {
    let mic = match microphone() {
        AVAuthorizationStatus::Authorized => Access::Granted,
        AVAuthorizationStatus::NotDetermined => Access::NotAsked,
        _ => Access::Denied,
    };
    vec![
        Permission {
            need: Need::Accessibility,
            name: "Accessibility",
            why: "To notice the dictation keys and to type the text",
            access: if trusted(false) { Access::Granted } else { Access::Denied },
        },
        Permission { need: Need::Microphone, name: "Microphone", why: "To hear you while you hold a key", access: mic },
    ]
}

pub fn ask_permission(need: Need) {
    match need {
        Need::Accessibility => {
            // This puts the app in the list, so that the user only has to switch it on.
            trusted(true);
            open_privacy("Privacy_Accessibility");
        }
        Need::Microphone if microphone() == AVAuthorizationStatus::NotDetermined => unsafe {
            let done = block2::RcBlock::new(|_: objc2::runtime::Bool| {});
            AVMediaTypeAudio.map(|t| AVCaptureDevice::requestAccessForMediaType_completionHandler(t, &done));
        },
        // Once refused, macOS doesn't ask again.
        Need::Microphone => open_privacy("Privacy_Microphone"),
    }
}

fn open_privacy(pane: &str) {
    _ = Command::new("/usr/bin/open").arg(format!("x-apple.systempreferences:com.apple.preference.security?{pane}")).spawn();
}

/// Whether the keys are seen.
pub fn listening() -> bool {
    !TAP.load(Relaxed).is_null()
}

// ---- Keys ----

fn listen() -> bool {
    if !TAP.load(Relaxed).is_null() {
        return true;
    }
    if !trusted(false) {
        return false;
    }
    let keys = [CGEventType::KeyDown, CGEventType::KeyUp, CGEventType::FlagsChanged];
    let clicks = [CGEventType::LeftMouseDown, CGEventType::RightMouseDown, CGEventType::OtherMouseDown];
    let mask = keys.iter().chain(&clicks).fold(0, |m, t| m | 1u64 << t.0);
    unsafe {
        let tap = CGEvent::tap_create(CGEventTapLocation::SessionEventTap, CGEventTapPlacement::HeadInsertEventTap, CGEventTapOptions::Default, mask, Some(on_event), null_mut());
        let Some(tap) = tap else { return false };
        let source = CFMachPort::new_run_loop_source(None, Some(&tap), 0);
        CFRunLoop::main().unwrap().add_source(source.as_deref(), kCFRunLoopCommonModes);
        CGEvent::tap_enable(&tap, true);
        TAP.store(CFRetained::into_raw(tap).as_ptr(), Relaxed);
    }
    true
}

/// The bit that says this very modifier key is down (NX_DEVICE...KEYMASK); the usual flags don't tell left from right.
fn modifier_bit(code: u32) -> Option<u64> {
    match code {
        59 => Some(0x1),
        56 => Some(0x2),
        60 => Some(0x4),
        55 => Some(0x8),
        54 => Some(0x10),
        58 => Some(0x20),
        61 => Some(0x40),
        62 => Some(0x2000),
        _ => None,
    }
}

/// Takes the keys for the caller: see `platform`.
#[allow(dead_code)] // until the windows use it
pub fn record(on_key: impl FnMut(u32, bool) + Send + 'static) -> Result<Recording, String> {
    if !listening() {
        return Err(format!("Allow {APP} under Accessibility in System Settings first."));
    }
    let (recorded, recording) = Recorded::new(on_key);
    *RECORDED.lock().unwrap() = Some(recorded);
    Ok(recording)
}

/// Whether the recording takes this event, and whether to hide it then. None if there's no recording.
fn recorded(code: u32, down: bool, repeat: bool) -> Option<bool> {
    // Taken out while it runs, so that what it calls may start another recording.
    let mut r = RECORDED.lock().unwrap().take()?;
    if r.finished() {
        return None;
    }
    // A repeat of a key that wasn't taken: it's held since before.
    let hide = r.event(code, down, repeat);
    RECORDED.lock().unwrap().get_or_insert(r);
    Some(hide)
}

/// Sees every key press and click. Of the keys only the hotkeys matter; nothing is stored. Must return fast.
unsafe extern "C-unwind" fn on_event(_: CGEventTapProxy, kind: CGEventType, event: NonNull<CGEvent>, _: *mut c_void) -> *mut CGEvent {
    let pass = event.as_ptr();
    if kind == CGEventType::TapDisabledByTimeout || kind == CGEventType::TapDisabledByUserInput {
        if let Some(tap) = unsafe { TAP.load(Relaxed).as_ref() } {
            CGEvent::tap_enable(tap, true);
        }
        return pass;
    }
    if matches!(kind, CGEventType::LeftMouseDown | CGEventType::RightMouseDown | CGEventType::OtherMouseDown) {
        controller::clicked();
        return pass;
    }
    let e = Some(unsafe { event.as_ref() });
    if CGEvent::integer_value_field(e, CGEventField::EventSourceUserData) == MAGIC {
        return pass;
    }
    let code = CGEvent::integer_value_field(e, CGEventField::KeyboardEventKeycode) as u32;
    let down = match kind {
        CGEventType::KeyDown => true,
        CGEventType::KeyUp => false,
        // Another modifier changing counts as a key press if any flag of it is on; that is close enough to cancel.
        _ => modifier_bit(code).map_or(true, |b| CGEvent::flags(e).0 & b != 0),
    };
    let repeat = CGEvent::integer_value_field(e, CGEventField::KeyboardEventAutorepeat) != 0;
    if let Some(hide) = recorded(code, down, repeat) {
        return if hide { null_mut() } else { pass };
    }
    if controller::key_event(code, down) && kind != CGEventType::FlagsChanged { null_mut() } else { pass }
}

/// The event tap sees all keys anyway.
pub fn hotkeys_changed() {}

pub fn hotkey_pressed() {}

pub fn is_down(code: u32) -> Option<bool> {
    // The key state is always "up" for the right-hand modifiers; their flag isn't. It's the same for both sides, which
    // is enough: in a combination either counts.
    let flag = match code {
        54 | 55 => Some(CGEventFlags::MaskCommand),
        58 | 61 => Some(CGEventFlags::MaskAlternate),
        59 | 62 => Some(CGEventFlags::MaskControl),
        56 | 60 => Some(CGEventFlags::MaskShift),
        _ => None,
    };
    Some(match flag {
        Some(f) => CGEventSource::flags_state(CGEventSourceStateID::CombinedSessionState).contains(f),
        None => CGEventSource::key_state(CGEventSourceStateID::CombinedSessionState, code as u16),
    })
}

// ---- The program in front ----

fn front() -> Option<Retained<NSRunningApplication>> {
    NSWorkspace::sharedWorkspace().frontmostApplication()
}

pub fn active_app() -> Option<String> {
    // Threads of our own have nothing else that frees what AppKit leaves behind.
    autoreleasepool(|_| front()?.localizedName().map(|n| n.to_string()))
}

/// The number of the front window, or of the process if it has none.
pub fn focus() -> Option<u64> {
    autoreleasepool(|_| {
        let pid = front()?.processIdentifier();
        Some(window_of(pid).unwrap_or(pid as u64))
    })
}

/// The process's front window. The list of windows needs no permission; only their names would.
fn window_of(pid: i32) -> Option<u64> {
    let option = CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
    let list = CGWindowListCopyWindowInfo(option, kCGNullWindowID)?;
    // Dictionaries that describe the windows, the front one first.
    let windows = unsafe { list.cast_unchecked::<CFDictionary<CFString, CFType>>() };
    let (owner, layer, number) = unsafe { (kCGWindowOwnerPID, kCGWindowLayer, kCGWindowNumber) };
    windows.iter().find_map(|w| {
        let get = |key: &CFString| -> Option<i64> { w.get(key)?.downcast_ref::<CFNumber>()?.as_i64() };
        // Layer 0 has the ordinary windows, not menus and the like.
        (get(owner) == Some(pid as i64) && get(layer) == Some(0)).then(|| get(number))?.map(|n| n as u64)
    })
}

// ---- Typing ----

const RETURN: u16 = 36;
const BACKSPACE: u16 = 51;
const SHIFT: u16 = 56;

/// With Command or Control still down, letters would act as shortcuts, and Backspace would take whole words.
fn wait_for_modifiers() {
    let held = CGEventFlags::MaskCommand | CGEventFlags::MaskControl | CGEventFlags::MaskAlternate | CGEventFlags::MaskShift;
    let since = std::time::Instant::now();
    // Not forever: a stuck key mustn't keep the words.
    while CGEventSource::flags_state(CGEventSourceStateID::CombinedSessionState).intersects(held) && since.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn pause() {
    std::thread::sleep(Duration::from_millis(8)); // some programs drop text that comes all at once
}

/// A real key's press or release, marked as ours.
fn press(code: u16, down: bool, flags: CGEventFlags) {
    let e = CGEvent::new_keyboard_event(None, code, down);
    let e = e.as_deref();
    CGEvent::set_flags(e, flags);
    CGEvent::set_integer_value_field(e, CGEventField::EventSourceUserData, MAGIC);
    CGEvent::post(CGEventTapLocation::HIDEventTap, e);
}

pub fn type_text(text: &str) {
    wait_for_modifiers();
    for (i, line) in text.replace("\r\n", "\n").split(['\n', '\r']).enumerate() {
        // Enter alone could send a half-finished chat message.
        if i > 0 {
            press(SHIFT, true, CGEventFlags::MaskShift);
            press(RETURN, true, CGEventFlags::MaskShift);
            press(RETURN, false, CGEventFlags::MaskShift);
            press(SHIFT, false, CGEventFlags(0));
            pause();
        }
        // An event holds at most 20 UTF-16 units; characters must not be split.
        let mut part: Vec<u16> = Vec::new();
        for c in line.chars() {
            if part.len() + c.len_utf16() > 20 {
                type_part(&part);
                part.clear();
            }
            part.extend_from_slice(c.encode_utf16(&mut [0; 2]));
        }
        type_part(&part);
    }
}

/// Presses Backspace that many times.
pub fn backspace(characters: usize) -> bool {
    wait_for_modifiers();
    for _ in 0..characters {
        press(BACKSPACE, true, CGEventFlags(0));
        press(BACKSPACE, false, CGEventFlags(0));
        pause();
    }
    true // each press says itself that no modifier is down
}

fn type_part(units: &[u16]) {
    if units.is_empty() {
        return;
    }
    for down in [true, false] {
        let e = CGEvent::new_keyboard_event(None, 0, down);
        let e = e.as_deref();
        unsafe { CGEvent::keyboard_set_unicode_string(e, units.len() as _, units.as_ptr()) };
        CGEvent::set_flags(e, CGEventFlags(0));
        CGEvent::set_integer_value_field(e, CGEventField::EventSourceUserData, MAGIC);
        CGEvent::post(CGEventTapLocation::HIDEventTap, e);
    }
    pause();
}

// ---- Label ----

impl Ui {
    fn new(mtm: MainThreadMarker) -> Ui {
        let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
        let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(100.0, 40.0));
        let panel = NSPanel::initWithContentRect_styleMask_backing_defer(NSPanel::alloc(mtm), frame, style, NSBackingStoreType::Buffered, false);
        panel.setLevel(NSStatusWindowLevel);
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setHasShadow(false);
        panel.setIgnoresMouseEvents(true);
        panel.setHidesOnDeactivate(false);
        panel.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::FullScreenAuxiliary);

        if let Some(view) = panel.contentView() {
            view.setWantsLayer(true);
        }

        Ui { panel }
    }

    /// Shows a picture with `scale` pixels per point.
    fn show(&self, mtm: MainThreadMarker, f: &Frame, scale: f64) {
        let Some(screen) = NSScreen::mainScreen(mtm) else { return };
        let area = screen.visibleFrame();
        let (w, h) = (f.w as f64 / scale, f.h as f64 / scale);
        // In pixels from the top left; macOS counts from the bottom.
        let whole = [0, 0, (area.size.width * scale) as i32, (area.size.height * scale) as i32];
        let (x, y) = position(settings::get().look.place, whole, f, scale as f32);
        let at = NSPoint::new(area.origin.x + x as f64 / scale, area.origin.y + area.size.height - y as f64 / scale - h);
        let Some(layer) = self.panel.contentView().and_then(|v| v.layer()) else { return };
        let Some(image) = image(f) else { return };
        // Without this, macOS would fade from each picture to the next.
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        self.panel.setFrame_display(NSRect::new(at, NSSize::new(w, h)), false);
        layer.setContentsScale(scale);
        unsafe { layer.setContents(Some(image.as_ref())) };
        CATransaction::commit();
        if !self.panel.isVisible() {
            self.panel.orderFrontRegardless();
        }
    }
}

fn image(f: &Frame) -> Option<CFRetained<CGImage>> {
    let data = CFData::from_bytes(&f.pixels);
    let provider = CGDataProvider::with_cf_data(Some(&data))?;
    let space = CGColorSpace::new_device_rgb()?;
    let info = CGBitmapInfo(CGImageAlphaInfo::PremultipliedFirst.0 | CGBitmapInfo::ByteOrder32Little.0);
    unsafe { CGImage::new(f.w, f.h, 8, 32, f.w * 4, Some(&space), info, Some(&provider), null(), false, CGColorRenderingIntent::RenderingIntentDefault) }
}

/// Puts the label on screen, by way of the main thread.
pub struct Label {
    text: Text,
    /// Pixels per point.
    scale: f64,
}

pub fn label() -> Result<Label, String> {
    Ok(Label { text: Text::new(), scale: 1.0 })
}

impl Screen for Label {
    const FPS: u32 = 60;

    fn place(&mut self) -> Place {
        let (tx, rx) = channel();
        on_main(move |mtm| _ = tx.send(NSScreen::mainScreen(mtm).map(|s| (s.backingScaleFactor(), s.visibleFrame().size.width))));
        let (scale, width) = rx.recv().ok().flatten().unwrap_or((1.0, 1000.0));
        self.scale = scale;
        Place { scale: scale as f32, width: (width * scale) as f32, glass: true }
    }

    fn width(&mut self, text: &str, scale: f32) -> f32 {
        self.text.width(text, scale)
    }

    fn line(&mut self, text: &str, scale: f32) -> Mask {
        self.text.line(text, scale)
    }

    fn show(&mut self, f: &Frame) {
        let f = Frame { pixels: f.pixels.clone(), ..*f };
        let scale = self.scale;
        // Waits, so that pictures can't pile up when the main thread is busy.
        let (tx, rx) = channel();
        on_main(move |mtm| {
            UI.with(|u| _ = u.get().map(|u| u.show(mtm, &f, scale)));
            _ = tx.send(());
        });
        _ = rx.recv();
    }

    fn hide(&mut self) {
        on_main(|_| UI.with(|u| _ = u.get().map(|u| u.panel.orderOut(None))));
    }
}

pub fn message(text: &str) {
    eprintln!("{APP}: {text}");
    // The text is an argument, not part of the script.
    let script = "on run a\ndisplay dialog (item 2 of a) with title (item 1 of a) buttons {\"OK\"} default button 1\nend run";
    _ = Command::new("/usr/bin/osascript").args(["-e", script, APP, text]).output();
}

/// The native settings window.
pub fn open_settings() {
    on_main(|_| unsafe { bridge::tad_ui_open_settings() });
}

// ---- Places ----

fn library() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Library")
}

pub fn settings_dir() -> PathBuf {
    data_dir()
}

pub fn data_dir() -> PathBuf {
    library().join("Application Support").join(APP)
}

pub fn locale() -> Option<String> {
    NSLocale::preferredLanguages().firstObject().map(|l| l.to_string())
}

pub fn curl() -> Command {
    Command::new("/usr/bin/curl")
}

const AGENT: &str = "io.github.dmytrokain.hovirka";

fn agent_file() -> PathBuf {
    library().join("LaunchAgents").join(format!("{AGENT}.plist"))
}

pub fn autostart() -> bool {
    agent_file().exists()
}

pub fn set_autostart(on: bool) -> Result<(), String> {
    let f = agent_file();
    let r = if on {
        let exe = std::env::current_exe().unwrap_or_default().display().to_string().replace('&', "&amp;").replace('<', "&lt;");
        let text = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n<key>Label</key><string>{AGENT}</string>\n<key>ProgramArguments</key><array><string>{exe}</string></array>\n<key>RunAtLoad</key><true/>\n</dict></plist>\n"
        );
        std::fs::create_dir_all(f.parent().unwrap()).and_then(|_| std::fs::write(f, text))
    } else {
        std::fs::remove_file(f)
    };
    r.map_err(|e| e.to_string())
}
