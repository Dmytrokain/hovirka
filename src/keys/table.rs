//! The keys of the keyboard: their codes on each system, and their names.

/// The kinds of modifiers, as bits. In a combination, either side counts.
pub const CTRL: u8 = 1;
pub const ALT: u8 = 2;
pub const SHIFT: u8 = 4;
/// Win, Command or Super.
pub const META: u8 = 8;

// not translated: names of keys, as in the settings file and on the keyboard
/// The kinds, in the order they are named in.
#[cfg(target_os = "macos")]
pub(super) const KINDS: [(u8, &str); 4] = [(CTRL, "Control"), (ALT, "Option"), (SHIFT, "Shift"), (META, "Command")];
#[cfg(windows)]
pub(super) const KINDS: [(u8, &str); 4] = [(CTRL, "Ctrl"), (ALT, "Alt"), (SHIFT, "Shift"), (META, "Win")];
#[cfg(target_os = "linux")]
pub(super) const KINDS: [(u8, &str); 4] = [(CTRL, "Ctrl"), (ALT, "Alt"), (SHIFT, "Shift"), (META, "Super")];

/// A key on the keyboard.
pub struct Key {
    /// The system's code for the key: see `Keys::event`.
    pub code: u32,
    pub name: &'static str,
    /// Which kind of modifier it is; 0 if it's none.
    pub modifier: u8,
}

const fn modifier(code: u32, name: &'static str, kind: u8) -> Key {
    Key { code, name, modifier: kind }
}

const fn plain(code: u32, name: &'static str) -> Key {
    Key { code, name, modifier: 0 }
}

// not translated: names of keys
/// Virtual key codes.
#[cfg(windows)]
pub const KEYS: &[Key] = &[
    modifier(162, "Left Ctrl", CTRL), modifier(163, "Right Ctrl", CTRL),
    modifier(164, "Left Alt", ALT), modifier(165, "Right Alt", ALT),
    modifier(160, "Left Shift", SHIFT), modifier(161, "Right Shift", SHIFT),
    modifier(91, "Left Win", META), modifier(92, "Right Win", META),
    plain(65, "A"), plain(66, "B"), plain(67, "C"), plain(68, "D"), plain(69, "E"), plain(70, "F"), plain(71, "G"),
    plain(72, "H"), plain(73, "I"), plain(74, "J"), plain(75, "K"), plain(76, "L"), plain(77, "M"), plain(78, "N"),
    plain(79, "O"), plain(80, "P"), plain(81, "Q"), plain(82, "R"), plain(83, "S"), plain(84, "T"), plain(85, "U"),
    plain(86, "V"), plain(87, "W"), plain(88, "X"), plain(89, "Y"), plain(90, "Z"), plain(48, "0"), plain(49, "1"),
    plain(50, "2"), plain(51, "3"), plain(52, "4"), plain(53, "5"), plain(54, "6"), plain(55, "7"), plain(56, "8"),
    plain(57, "9"), plain(112, "F1"), plain(113, "F2"), plain(114, "F3"), plain(115, "F4"), plain(116, "F5"),
    plain(117, "F6"), plain(118, "F7"), plain(119, "F8"), plain(120, "F9"), plain(121, "F10"), plain(122, "F11"),
    plain(123, "F12"), plain(124, "F13"), plain(125, "F14"), plain(126, "F15"), plain(127, "F16"),
    plain(128, "F17"), plain(129, "F18"), plain(130, "F19"), plain(131, "F20"), plain(132, "F21"),
    plain(133, "F22"), plain(134, "F23"), plain(135, "F24"), plain(32, "Space"), plain(9, "Tab"),
    plain(13, "Enter"), plain(8, "Backspace"), plain(45, "Insert"), plain(46, "Delete"), plain(36, "Home"),
    plain(35, "End"), plain(33, "Page Up"), plain(34, "Page Down"), plain(37, "Left"), plain(38, "Up"),
    plain(39, "Right"), plain(40, "Down"), plain(20, "Caps Lock"), plain(145, "Scroll Lock"), plain(19, "Pause"),
    plain(44, "Print Screen"), plain(144, "Num Lock"), plain(93, "Menu key"), plain(96, "Numpad 0"),
    plain(97, "Numpad 1"), plain(98, "Numpad 2"), plain(99, "Numpad 3"), plain(100, "Numpad 4"),
    plain(101, "Numpad 5"), plain(102, "Numpad 6"), plain(103, "Numpad 7"), plain(104, "Numpad 8"),
    plain(105, "Numpad 9"), plain(106, "Numpad *"), plain(107, "Numpad +"), plain(109, "Numpad -"),
    plain(110, "Numpad ."), plain(111, "Numpad /"), plain(186, ";"), plain(187, "="), plain(188, ","),
    plain(189, "-"), plain(190, "."), plain(191, "/"), plain(192, "`"), plain(219, "["), plain(220, "\\"),
    plain(221, "]"), plain(222, "'"), plain(226, "<"),
];

// not translated: names of keys
/// Mac virtual key codes.
#[cfg(target_os = "macos")]
pub const KEYS: &[Key] = &[
    modifier(59, "Left Control", CTRL), modifier(62, "Right Control", CTRL),
    modifier(58, "Left Option", ALT), modifier(61, "Right Option", ALT),
    modifier(56, "Left Shift", SHIFT), modifier(60, "Right Shift", SHIFT),
    modifier(55, "Left Command", META), modifier(54, "Right Command", META),
    plain(0, "A"), plain(1, "S"), plain(2, "D"), plain(3, "F"), plain(4, "H"), plain(5, "G"), plain(6, "Z"),
    plain(7, "X"), plain(8, "C"), plain(9, "V"), plain(11, "B"), plain(12, "Q"), plain(13, "W"), plain(14, "E"),
    plain(15, "R"), plain(16, "Y"), plain(17, "T"), plain(31, "O"), plain(32, "U"), plain(34, "I"), plain(35, "P"),
    plain(37, "L"), plain(38, "J"), plain(40, "K"), plain(45, "N"), plain(46, "M"), plain(33, "["), plain(30, "]"),
    plain(39, "'"), plain(41, ";"), plain(42, "\\"), plain(43, ","), plain(44, "/"), plain(47, "."), plain(50, "`"),
    plain(24, "="), plain(27, "-"), plain(10, "§"), plain(29, "0"), plain(18, "1"), plain(19, "2"), plain(20, "3"),
    plain(21, "4"), plain(23, "5"), plain(22, "6"), plain(26, "7"), plain(28, "8"), plain(25, "9"),
    plain(122, "F1"), plain(120, "F2"), plain(99, "F3"), plain(118, "F4"), plain(96, "F5"), plain(97, "F6"),
    plain(98, "F7"), plain(100, "F8"), plain(101, "F9"), plain(109, "F10"), plain(103, "F11"), plain(111, "F12"),
    plain(105, "F13"), plain(107, "F14"), plain(113, "F15"), plain(106, "F16"), plain(64, "F17"), plain(79, "F18"),
    plain(80, "F19"), plain(90, "F20"), plain(49, "Space"), plain(48, "Tab"), plain(36, "Return"),
    plain(51, "Delete"), plain(117, "Forward Delete"), plain(115, "Home"), plain(119, "End"), plain(116, "Page Up"),
    plain(121, "Page Down"), plain(123, "Left"), plain(126, "Up"), plain(124, "Right"), plain(125, "Down"),
    plain(57, "Caps Lock"), plain(114, "Help"), plain(82, "Numpad 0"), plain(83, "Numpad 1"), plain(84, "Numpad 2"),
    plain(85, "Numpad 3"), plain(86, "Numpad 4"), plain(87, "Numpad 5"), plain(88, "Numpad 6"),
    plain(89, "Numpad 7"), plain(91, "Numpad 8"), plain(92, "Numpad 9"), plain(67, "Numpad *"),
    plain(69, "Numpad +"), plain(78, "Numpad -"), plain(65, "Numpad ."), plain(75, "Numpad /"),
    plain(76, "Numpad Enter"), plain(81, "Numpad ="),
];

// not translated: names of keys
/// X11 key codes: the kernel's, plus 8.
#[cfg(target_os = "linux")]
pub const KEYS: &[Key] = &[
    modifier(37, "Left Ctrl", CTRL), modifier(105, "Right Ctrl", CTRL),
    modifier(64, "Left Alt", ALT), modifier(108, "Right Alt", ALT),
    modifier(50, "Left Shift", SHIFT), modifier(62, "Right Shift", SHIFT),
    modifier(133, "Left Super", META), modifier(134, "Right Super", META),
    plain(24, "Q"), plain(25, "W"), plain(26, "E"), plain(27, "R"), plain(28, "T"), plain(29, "Y"), plain(30, "U"),
    plain(31, "I"), plain(32, "O"), plain(33, "P"), plain(34, "["), plain(35, "]"), plain(38, "A"), plain(39, "S"),
    plain(40, "D"), plain(41, "F"), plain(42, "G"), plain(43, "H"), plain(44, "J"), plain(45, "K"), plain(46, "L"),
    plain(47, ";"), plain(48, "'"), plain(49, "`"), plain(51, "\\"), plain(52, "Z"), plain(53, "X"), plain(54, "C"),
    plain(55, "V"), plain(56, "B"), plain(57, "N"), plain(58, "M"), plain(59, ","), plain(60, "."), plain(61, "/"),
    plain(10, "1"), plain(11, "2"), plain(12, "3"), plain(13, "4"), plain(14, "5"), plain(15, "6"), plain(16, "7"),
    plain(17, "8"), plain(18, "9"), plain(19, "0"), plain(20, "-"), plain(21, "="), plain(67, "F1"),
    plain(68, "F2"), plain(69, "F3"), plain(70, "F4"), plain(71, "F5"), plain(72, "F6"), plain(73, "F7"),
    plain(74, "F8"), plain(75, "F9"), plain(76, "F10"), plain(95, "F11"), plain(96, "F12"), plain(191, "F13"),
    plain(192, "F14"), plain(193, "F15"), plain(194, "F16"), plain(195, "F17"), plain(196, "F18"),
    plain(197, "F19"), plain(198, "F20"), plain(199, "F21"), plain(200, "F22"), plain(201, "F23"),
    plain(202, "F24"), plain(65, "Space"), plain(23, "Tab"), plain(36, "Enter"), plain(22, "Backspace"),
    plain(118, "Insert"), plain(119, "Delete"), plain(110, "Home"), plain(115, "End"), plain(112, "Page Up"),
    plain(117, "Page Down"), plain(113, "Left"), plain(111, "Up"), plain(114, "Right"), plain(116, "Down"),
    plain(66, "Caps Lock"), plain(78, "Scroll Lock"), plain(127, "Pause"), plain(107, "Print Screen"),
    plain(77, "Num Lock"), plain(135, "Menu key"), plain(94, "<"), plain(90, "Numpad 0"), plain(87, "Numpad 1"),
    plain(88, "Numpad 2"), plain(89, "Numpad 3"), plain(83, "Numpad 4"), plain(84, "Numpad 5"),
    plain(85, "Numpad 6"), plain(79, "Numpad 7"), plain(80, "Numpad 8"), plain(81, "Numpad 9"),
    plain(63, "Numpad *"), plain(86, "Numpad +"), plain(82, "Numpad -"), plain(91, "Numpad ."),
    plain(106, "Numpad /"), plain(104, "Numpad Enter"),
];

pub fn key(code: u32) -> Option<&'static Key> {
    KEYS.iter().find(|k| k.code == code)
}

/// Which kind of modifier this key is; 0 if it's none.
pub(super) fn modifier_of(code: u32) -> u8 {
    key(code).map_or(0, |k| k.modifier)
}
