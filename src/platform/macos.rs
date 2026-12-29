//! macOS: an event tap for the keys, `CGEvent` for typing, and AppKit for the label and the menu bar icon.
//! Seeing the keys and typing need the Accessibility permission, which the user gives in System Settings.

use std::cell::OnceCell;
use std::ffi::c_void;
use std::path::PathBuf;
use std::process::Command;
use std::ptr::{NonNull, null_mut};
use std::sync::atomic::{AtomicPtr, Ordering::Relaxed};
use std::time::Duration;

use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{AnyThread, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::*;
use objc2_application_services::{AXIsProcessTrustedWithOptions, kAXTrustedCheckOptionPrompt};
use objc2_core_foundation::{CFBoolean, CFDictionary, CFMachPort, CFRunLoop, kCFRunLoopCommonModes};
use objc2_core_graphics::*;
use objc2_quartz_core as _;
use objc2_foundation::{NSData, NSLocale, NSPoint, NSRect, NSSize, NSString};

use super::{APP, single};
use crate::controller;
pub use single::quit_running;

/// Marks our own simulated key presses, so the event tap ignores them.
const MAGIC: i64 = 0x7A5D_1C7A;

/// Regular and bold, for the settings window.
pub const UI_FONTS: (&str, &str) = ("/System/Library/Fonts/SFNS.ttf", "/System/Library/Fonts/SFNS.ttf");

struct Ui {
    panel: Retained<NSPanel>,
    text: Retained<NSTextField>,
    // Kept alive.
    _status: Retained<NSStatusItem>,
    _menu: Retained<Menu>,
}

thread_local!(static UI: OnceCell<Ui> = const { OnceCell::new() });
static TAP: AtomicPtr<CFMachPort> = AtomicPtr::new(null_mut());

pub fn run(first_run: bool) -> Result<(), String> {
    if !single::start(|| on_main(|_| quit()))? {
        return Ok(());
    }
    let mtm = MainThreadMarker::new().ok_or("not on the main thread")?;
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    UI.with(|u| _ = u.set(Ui::new(mtm)));
    controller::start();
    if !listen(true) {
        // Asked for the permission just now: start listening as soon as it's given.
        std::thread::spawn(|| {
            while !trusted(false) {
                std::thread::sleep(Duration::from_secs(1));
            }
            on_main(|_| _ = listen(false));
        });
    }
    if first_run {
        controller::open_settings();
    }
    app.run();
    Ok(())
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

// ---- Keys ----

fn listen(ask: bool) -> bool {
    if !trusted(ask) {
        return false;
    }
    let mask = [CGEventType::KeyDown, CGEventType::KeyUp, CGEventType::FlagsChanged].iter().fold(0, |m, t| m | 1u64 << t.0);
    unsafe {
        let tap = CGEvent::tap_create(CGEventTapLocation::SessionEventTap, CGEventTapPlacement::HeadInsertEventTap, CGEventTapOptions::Default, mask, Some(on_event), null_mut());
        let Some(tap) = tap else { return false };
        let source = CFMachPort::new_run_loop_source(None, Some(&tap), 0);
        CFRunLoop::main().unwrap().add_source(source.as_deref(), kCFRunLoopCommonModes);
        CGEvent::tap_enable(&tap, true);
        TAP.store(objc2_core_foundation::CFRetained::into_raw(tap).as_ptr(), Relaxed);
    }
    true
}

/// The bit that says this very modifier key is down; the usual flags don't tell left from right.
fn modifier_bit(code: u32) -> Option<u64> {
    match code {
        54 => Some(0x10),
        61 => Some(0x40),
        62 => Some(0x2000),
        _ => None,
    }
}

/// Sees every key press. Only the hotkeys matter; nothing is stored. Must return fast.
unsafe extern "C-unwind" fn on_event(_: CGEventTapProxy, kind: CGEventType, event: NonNull<CGEvent>, _: *mut c_void) -> *mut CGEvent {
    let pass = event.as_ptr();
    if kind == CGEventType::TapDisabledByTimeout || kind == CGEventType::TapDisabledByUserInput {
        if let Some(tap) = unsafe { TAP.load(Relaxed).as_ref() } {
            CGEvent::tap_enable(tap, true);
        }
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
    if controller::key_event(code, down) && kind != CGEventType::FlagsChanged { null_mut() } else { pass }
}

/// The event tap sees all keys anyway.
pub fn hotkeys_changed() {}

pub fn hotkey_pressed() {}

pub fn is_down(code: u32) -> Option<bool> {
    Some(CGEventSource::key_state(CGEventSourceStateID::CombinedSessionState, code as u16))
}

// ---- Typing ----

pub fn type_text(text: &str) {
    // With Command or Control still down, letters would act as shortcuts.
    let held = CGEventFlags::MaskCommand | CGEventFlags::MaskControl | CGEventFlags::MaskAlternate | CGEventFlags::MaskShift;
    while CGEventSource::flags_state(CGEventSourceStateID::CombinedSessionState).intersects(held) {
        std::thread::sleep(Duration::from_millis(10));
    }
    // An event holds at most 20 UTF-16 units; characters must not be split.
    let mut part: Vec<u16> = Vec::new();
    for c in text.chars() {
        if part.len() + c.len_utf16() > 20 {
            type_part(&part);
            part.clear();
        }
        part.extend_from_slice(c.encode_utf16(&mut [0; 2]));
    }
    type_part(&part);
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
    std::thread::sleep(Duration::from_millis(8)); // some programs drop text that comes all at once
}

// ---- Label and menu ----

define_class!(
    /// Handles the menu bar menu.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ()]
    struct Menu;

    impl Menu {
        #[unsafe(method(settings:))]
        fn settings(&self, _: Option<&AnyObject>) {
            controller::open_settings();
        }

        #[unsafe(method(copyLast:))]
        fn copy_last(&self, _: Option<&AnyObject>) {
            let board = NSPasteboard::generalPasteboard();
            board.clearContents();
            board.setString_forType(&NSString::from_str(&controller::last_text()), unsafe { NSPasteboardTypeString });
        }

        #[unsafe(method(quit:))]
        fn quit(&self, _: Option<&AnyObject>) {
            quit();
        }
    }

    unsafe impl NSObjectProtocol for Menu {}

    unsafe impl NSMenuDelegate for Menu {
        /// Built anew each time it opens, so it always shows the current hotkeys.
        #[unsafe(method(menuNeedsUpdate:))]
        fn menu_needs_update(&self, menu: &NSMenu) {
            menu.removeAllItems();
            let mtm = self.mtm();
            for line in controller::summary() {
                menu.addItem(&self.item(mtm, &line, None));
            }
            menu.addItem(&NSMenuItem::separatorItem(mtm));
            menu.addItem(&self.item(mtm, "Settings…", Some(sel!(settings:))));
            if !controller::last_text().is_empty() {
                menu.addItem(&self.item(mtm, "Copy last text", Some(sel!(copyLast:))));
            }
            menu.addItem(&self.item(mtm, "Quit", Some(sel!(quit:))));
        }
    }
);

impl Menu {
    fn new(mtm: MainThreadMarker) -> Retained<Menu> {
        let this = Menu::alloc(mtm).set_ivars(());
        unsafe { msg_send![super(this), init] }
    }

    fn item(&self, mtm: MainThreadMarker, title: &str, action: Option<objc2::runtime::Sel>) -> Retained<NSMenuItem> {
        unsafe {
            let i = NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(mtm), &NSString::from_str(title), action, &NSString::new());
            i.setTarget(Some(self));
            i
        }
    }
}

impl Ui {
    fn new(mtm: MainThreadMarker) -> Ui {
        let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
        let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(100.0, 40.0));
        let panel = NSPanel::initWithContentRect_styleMask_backing_defer(NSPanel::alloc(mtm), frame, style, NSBackingStoreType::Buffered, false);
        panel.setLevel(NSStatusWindowLevel);
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setIgnoresMouseEvents(true);
        panel.setHidesOnDeactivate(false);
        panel.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::FullScreenAuxiliary);

        let text = NSTextField::wrappingLabelWithString(&NSString::new(), mtm);
        text.setTextColor(Some(&NSColor::whiteColor()));
        text.setFont(Some(&NSFont::systemFontOfSize(15.0)));
        if let Some(view) = panel.contentView() {
            view.setWantsLayer(true);
            view.addSubview(&text);
        }

        let menu = Menu::new(mtm);
        let status = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
        if let Some(button) = status.button(mtm) {
            let icon = NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str("mic.fill"), Some(&NSString::from_str(APP)));
            let icon = icon.or_else(|| {
                let i = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(include_bytes!("../../res/icon.png")))?;
                i.setSize(NSSize::new(18.0, 18.0));
                Some(i)
            });
            button.setImage(icon.as_deref());
        }
        let m = NSMenu::new(mtm);
        m.setAutoenablesItems(true);
        m.setDelegate(Some(ProtocolObject::from_ref(&*menu)));
        status.setMenu(Some(&m));
        Ui { panel, text, _status: status, _menu: menu }
    }

    fn show(&self, mtm: MainThreadMarker, label: &str) {
        const PAD: (f64, f64) = (18.0, 9.0);
        const MAX_LINES: f64 = 3.0;
        let Some(screen) = NSScreen::mainScreen(mtm) else { return };
        let area = screen.visibleFrame();
        let width = 700f64.min(area.size.width * 0.9);
        let measure = |s: &str| {
            self.text.setStringValue(&NSString::from_str(s));
            self.text.sizeThatFits(NSSize::new(width, 10_000.0))
        };
        // Long text loses its beginning.
        let line = measure("X").height;
        let mut size = measure(label);
        let words: Vec<&str> = label.split_whitespace().collect();
        let mut skip = 1;
        while size.height > line * (MAX_LINES + 0.5) && skip + 1 < words.len() {
            skip += 1;
            size = measure(&format!("●  …{}", words[skip..].join(" ")));
        }
        let (w, h) = (size.width.ceil() + 2.0 * PAD.0, size.height.ceil() + 2.0 * PAD.1);
        let at = NSPoint::new(area.origin.x + (area.size.width - w) / 2.0, area.origin.y + 40.0);
        self.panel.setFrame_display(NSRect::new(at, NSSize::new(w, h)), true);
        self.text.setFrame(NSRect::new(NSPoint::new(PAD.0, PAD.1), NSSize::new(size.width.ceil(), size.height.ceil())));
        if let Some(layer) = self.panel.contentView().and_then(|v| v.layer()) {
            let color = NSColor::colorWithSRGBRed_green_blue_alpha(0.125, 0.125, 0.157, 0.92).CGColor();
            layer.setBackgroundColor(Some(&color));
            layer.setCornerRadius(line / 2.0 + PAD.1);
        }
        self.panel.orderFrontRegardless();
    }
}

pub fn show_label(text: &str) {
    let text = text.to_string();
    on_main(move |mtm| UI.with(|u| _ = u.get().map(|u| u.show(mtm, &text))));
}

pub fn hide_label() {
    on_main(|_| UI.with(|u| _ = u.get().map(|u| u.panel.orderOut(None))));
}

pub fn message(text: &str) {
    eprintln!("{APP}: {text}");
    // The text is an argument, not part of the script.
    let script = "on run a\ndisplay dialog (item 2 of a) with title (item 1 of a) buttons {\"OK\"} default button 1\nend run";
    _ = Command::new("/usr/bin/osascript").args(["-e", script, APP, text]).output();
}

/// Clicking the menu item opens a window of another process, which macOS brings to the front itself.
pub fn show_settings_window() {}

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

const AGENT: &str = "io.github.dmytrokain.tinyasr-dictate";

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
