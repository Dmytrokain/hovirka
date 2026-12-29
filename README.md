# TinyASR Dictate

Hold a key, speak, release: your words are typed wherever the cursor is, in any Windows program. English and Ukrainian. It works offline, and your voice never leaves the computer.

[Українською](README.uk.md)

## Install

1. Download `TinyASR-Dictate-Setup.exe` from the [latest release](../../releases/latest) and run it. No administrator rights are needed.
2. The installer isn't signed, so Windows may show "Windows protected your PC". Choose **More info**, then **Run anyway**.
3. The settings window opens the first time. Try dictating into its text box.

It needs 64-bit Windows 10 or 11 and a microphone.

## Use

| Hold | To dictate in |
|---|---|
| **Right Ctrl** | English |
| **Right Alt** | Ukrainian |

- The words show near the bottom of the screen while you speak, and may still change. What gets typed when you release comes from a more accurate pass over the whole recording.
- Pressing any other key while holding cancels the dictation, so shortcuts and AltGr characters keep working.
- Click the microphone icon in the system tray for the settings: keys, microphone, live words, and starting with Windows. Right-click it to copy the last text or quit.

If nothing is typed:

- **"Microphone is silent"**: check that it isn't muted, and that desktop apps may use it in Windows Settings > Privacy & security > Microphone.
- **A program running as administrator**: Windows doesn't let other programs type into it, unless TinyASR Dictate runs as administrator too.

## Privacy

The microphone is open only while you hold a key. Audio is never saved, and the app makes no network connections. To notice the hotkeys it has to see key presses, but it doesn't store them.

## Build

With [Rust](https://rustup.rs) (MSVC build tools) and [Inno Setup 7](https://jrsoftware.org/isdl.php):

    .\build.ps1

This runs the tests and makes `dist\TinyASR-Dictate-Setup.exe`. For the app alone, `cargo run --release`.

| File | What it does |
|---|---|
| `src/app.rs` | The keyboard hook and what happens when |
| `src/keys.rs` | Hold-to-talk logic, languages and available hotkeys |
| `src/audio.rs` | Microphone and conversion to 16 kHz |
| `src/recog.rs` | Speech recognition, live and final |
| `src/typing.rs` | Typing into other programs |
| `src/overlay.rs`, `src/tray.rs`, `src/settings_window.rs` | What you see |
| `src/cli.rs` | Checks without the hotkeys, such as `tinyasr-dictate.exe --live en speech.wav \| more` |

For a new version, change it in `Cargo.toml` and `res/app.rc`.

## Credits

Speech recognition is by [tinyasr](https://github.com/dkaraush/tinyasr) (Apache 2.0; its source is in `vendor/tinyasr`), with [Silero VAD](https://github.com/snakers4/silero-vad) (MIT). See [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).
