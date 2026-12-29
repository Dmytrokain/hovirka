<p align="center"><img src="res/icon-512.png" width="128" alt=""></p>

<h1 align="center">TinyASR Dictate</h1>

Hold a key, speak, release: your words are typed wherever the cursor is, in any program. It covers every language of [tinyasr](https://github.com/dkaraush/tinyasr), works offline, and never sends your voice anywhere.

[Українською](README.uk.md)

<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/settings-dark.png"><img src="docs/settings-light.png" width="600" alt="The settings window: a key for each language, the microphone, and two switches"></picture></p>

| System | State |
|---|---|
| Windows 10 and 11 | Works |
| Linux with X11 | Works |
| Linux with Wayland | Only in programs that run through XWayland, see [below](#linux) |
| macOS 11 and later | Written and type-checked, but not yet tried on a real Mac |

## Why this one

**Above all, it's fast.** The text is ready about 0.05 to 0.3 seconds after you release the key on a desktop PC (Ryzen 7 5700X, no graphics card involved): a pause of 0.04 to 0.15 s so the last word isn't cut, plus the 0 to 0.16 s that recognition took in our tests. Four things make that possible:

- **It works while you speak.** Finished sentences are already recognized when you release the key, so only the end is left, even after a long dictation.
- **Nothing travels over a network.** There is no upload, no queue, and no waiting for a slow connection.
- **It never has to guess the language.** The key you hold says it.
- **The models are small and stay in memory.** On the same PC, a 10-second recording takes about a quarter of a second from start to finish.

**The rest comes with it:**

- **Private.** Your voice never leaves the computer, and dictation works on a plane too.
- **Free, without limits.** No account, subscription, or number of words per week.
- **Native and light.** It is one compiled program written in Rust that talks to each system directly, with no browser, Electron or Python inside. On Windows, with English and Ukrainian ready, it takes about 65 to 85 MB of memory, and about 105 MB while you dictate. Between dictations it uses no processor time. Each further language file adds about 50 MB of memory and a 30 to 40 MB download.
- **Many languages, small ones too.** 94 languages and variants, with punctuation and capital letters.

### Compared with other kinds of dictation

| | TinyASR Dictate | Windows voice typing (Win+H) | Cloud services | Apps built on Whisper |
|---|---|---|---|---|
| Works offline | Yes | [No](https://support.microsoft.com/en-us/windows/use-voice-typing-to-talk-instead-of-type-on-your-pc-fec94565-c4bd-329d-e59a-af033fa5689f) | No | Yes |
| Your voice stays on the computer | Yes | No | No | Yes |
| Waiting depends on | Your processor | The connection | The connection | Your processor or graphics card, and the model |
| Download | 30 to 40 MB per language file | None | The app | [75 MB to 2.9 GB](https://github.com/ggml-org/whisper.cpp/blob/master/models/README.md) for all languages together |
| Made for live words | Yes | Yes | Varies | No: Whisper hears [30-second windows](https://github.com/openai/whisper#python-usage) |
| Cost | Free | Free | Often a subscription | Varies |

We haven't timed the others side by side, so this table compares how they work, not seconds.

### How accurate tinyasr is

These are the word error rates its author [published](https://github.com/dkaraush/tinyasr#models): of 100 words, how many come out wrong. Lower is better. The recordings are from FLEURS, a public test set.

| | tinyasr | Google ML Kit | Apple Speech | Apple Dictation |
|---|---|---|---|---|
| Ukrainian | **6.5** | not available | not available | 12.9 |
| Polish | **7.0** | 11.9 | not available | 12.8 |
| Arabic | **5.0** | not available | not available | 19.1 |
| Hindi | **10.4** | 26.5 | 26.1 | 30.9 |
| English | 7.8 | 11.6 | **7.4** | 12.1 |
| German | 7.7 | 13.6 | **6.8** | 13.7 |
| Spanish | 5.7 | 7.4 | **4.9** | 7.6 |

So it's strongest where the big companies offer less, such as Ukrainian, where it makes half as many mistakes as Apple Dictation. In the largest languages, Apple's newest recognizer is slightly ahead, but only runs on Apple devices.

### When something else suits you better

- You want your words **rewritten**: filler words removed, or an email made out of loose thoughts. This app types what you said. Some cloud services do that.
- You **mix languages** in one sentence. Here each dictation is in one language.
- You need the **highest accuracy at any price**, for example for transcribing noisy recordings. Large models on a graphics card or in the cloud may do better.

## Install

Get the file for your system from the [latest release](../../releases/latest). The programs aren't signed, so Windows and macOS warn about them the first time.

- **Windows**: run `TinyASR-Dictate-Setup.exe`. At the warning, choose **More info**, then **Run anyway**. No administrator rights are needed.
- **macOS**: open `TinyASR-Dictate.dmg` and drag the app to Applications. If macOS refuses to open it, allow it in System Settings > Privacy & Security. Then allow **Accessibility** (to see the hotkeys and to type) and the **microphone** when asked.
- **Linux**: install the `.deb`, or unpack the `.tar.gz` into `/`. It needs `curl`.

The settings open at the first start. Choose your languages there; each one is downloaded once, 30 to 40 MB.

## Use

Choose any number of languages, each with its own key. To begin with there is English, and your system's language if that is another one:

| | First key | Second key | Others to choose from |
|---|---|---|---|
| Windows, Linux | Right Ctrl | Right Alt | Menu, Insert, Scroll Lock, F1 to F12 |
| macOS | Right Option | Right Command | Right Control, F1 to F12 |

<p align="center"><img src="docs/label.png" width="700" alt="Three lines of dictated text on a soft dark gradient, with a blue wave below them"></p>

- The words show near the bottom of the screen while you speak, and may still change. The last three lines show: new ones come in at the bottom, and older ones move up and disappear. The wave below them moves with your voice, so you can see that the microphone hears you. What gets typed is a more accurate second pass.
- Pressing another key while holding cancels, so shortcuts and AltGr characters keep working.
- The tray or menu bar icon has the settings and the last text. Starting the app again also opens the settings.

## How it works

```
hold key ─► microphone ─► 16 kHz mono ─┬─► live pass ─────► words on screen
                                       └─► accurate pass ─► release key ─► text typed at the cursor
```

1. **Key.** The app sees a hotkey go down and starts at once. Its language is known from the key.
2. **Microphone.** It's opened only now (tens of milliseconds) and closed soon after release: 0.04 s later if you had already stopped speaking, and up to 0.15 s later if not, so the last word isn't cut. Holds under 0.3 s count as an ordinary key press.
3. **Resampling.** Whatever the microphone delivers is mixed to mono and converted to the 16 kHz that tinyasr needs, with a windowed-sinc filter.
4. **Two passes, while you speak.** tinyasr's streaming `Session` makes the live words, refreshed about every 0.3 s. Its `Transcription` makes the final text in pieces, sentence by sentence, so only the end is left to do on release. In our tests the text was ready within 0.16 s of the end of the recording on a desktop PC, and 0.5 s on a single core.
5. **Typing.** Once no Ctrl, Alt or Shift is down, the text is typed as if on the keyboard. The clipboard isn't touched. Line breaks become spaces, because Enter could send a half-finished message.

### Languages, and why there is no automatic detection

tinyasr recognizes one language at a time and never guesses it. It does come with a separate detector, *tinylid*. This app doesn't use it, on purpose:

- **Speed.** Detection has to hear some speech before recognition can start, which delays both the live words and the final text.
- **Accuracy.** A short phrase often isn't enough to tell similar languages apart, and a wrong guess ruins all of it.

A key per language costs no time and can't guess wrong. All chosen models stay in memory, so switching languages is instant; each file takes about 50 MB.

The models are in 37 files, some with several languages. `src/langs.rs` lists 94 languages and variants, such as Serbian in two scripts or regional Arabic, with each file's size and SHA-256. Languages in the same file share one download and one model in memory. English is in several files, so it uses the one another chosen language needs anyway. A download that doesn't match its checksum is thrown away.

## What it's built on, and what was added

**From others:**

| Project | Used for |
|---|---|
| [tinyasr](https://github.com/dkaraush/tinyasr) by dkaraush (Apache 2.0) | All speech recognition: the engine, unmodified in `vendor/tinyasr`, and the models. They are Zipformer-type networks with 4-bit weights that run on the CPU. |
| [Silero VAD](https://github.com/snakers4/silero-vad) (MIT) | Finding where there is speech. Part of the program (2 MB). |
| [cpal](https://github.com/RustAudio/cpal) | The microphone on every system |
| [egui / eframe](https://github.com/emilk/egui) | The settings window |
| windows-sys, objc2, x11rb, ksni, cosmic-text | Calling each system, and drawing the label's text |
| [Inter](https://github.com/rsms/inter) (OFL 1.1) | The label's font, part of the program |

tinyasr is a library: it turns audio samples into words, and has no program for the desktop. **Added here:** hold-to-talk keys, microphone capture and resampling, running both passes together, typing into other programs, the live label, the tray icon, settings, model downloads, and the installers.

Two small corrections are made to what tinyasr returns. It gets 0.3 s of silence before your speech, because otherwise it sometimes lost the first word when people spoke at once. And a doubled full stop after Japanese or Chinese sentences is removed.

### Structure

| File | What it does |
|---|---|
| `src/controller.rs` | What happens when, the same on every system |
| `src/keys.rs` | Hold-to-talk logic and the available hotkeys |
| `src/audio.rs` | Microphone and resampling |
| `src/label.rs` | Drawing and animating the label, the same on every system |
| `src/recog.rs` | Loading models, the live pass and the final pass |
| `src/langs.rs`, `src/models.rs` | The list of languages; downloading and checking models |
| `src/settings.rs`, `src/settings_window.rs` | The settings file and its window |
| `src/platform/` | Everything that differs between systems |
| `src/cli.rs` | Checks without the hotkeys, such as `--live uk speech.wav`, `--type TEXT` or `--mic-test` |

Keys, microphone, recognition and the label each have their own thread, so none holds up another. The label is redrawn 60 times a second (30 on Linux), only while it is visible. The settings window is a separate process: it saves a file, and the running app notices. That keeps the part that is always running small, and a problem in the window can't stop dictation.

### What is done differently on each system

| | Windows | macOS | Linux (X11) |
|---|---|---|---|
| Seeing the keys | Low-level keyboard hook | Event tap | XInput 2 raw events |
| Hiding F-keys from other programs | The hook swallows them | The tap swallows them | Key grab |
| Typing | `SendInput` with Unicode | `CGEvent` with Unicode | XTEST |
| Showing the label | Layered Win32 window | AppKit panel | X window; the background is solid if the desktop has no compositor |
| Icon | Notification area | Menu bar | StatusNotifierItem |
| Start at sign-in | `Run` registry value | LaunchAgent | Autostart `.desktop` file |
| Only one copy | Mutex | Socket | Socket |

#### Windows

- Right Alt on layouts with AltGr also sends a made-up Left Ctrl. It's ignored, or each dictation would cancel itself.
- Pressing and releasing Alt alone opens a program's menu. A meaningless key press in between prevents it.
- Windows doesn't let ordinary programs type into ones running as administrator.
- The C runtime is built in, so nothing else has to be installed.

#### macOS

- Seeing keys and typing both need the Accessibility permission. If it's given while the app runs, the hotkeys start working without a restart.
- macOS reports modifier keys as a set of flags, with separate bits for left and right. The app reads those to tell Right Option from Left Option.
- One typing event holds 20 UTF-16 units, so text is sent in pieces that never split a character.

#### Linux

- X11 can only press keys, not send characters. The characters needed are put on keys the layout leaves empty, those are pressed, and then emptied again. This works for any script and layout.
- **Wayland** deliberately keeps programs from seeing each other's keys and typing into each other. The app says so when it starts there. Proper support would go through the desktop's GlobalShortcuts and RemoteDesktop portals, and isn't written yet. Until then, choose an X11 session where your system offers one.
- GNOME shows tray icons only with an extension. Start the app again to reach the settings.

## Privacy

The microphone is open only while you hold a key, and audio is never saved. The only network access is downloading the languages you choose, from GitHub. To notice the hotkeys the app has to see key presses, but it doesn't store them.

## If nothing is typed

- **"This language isn't downloaded yet"**: open the settings and wait for **Ready**.
- **"Microphone is silent"**: check that it isn't muted, and that apps may use it in the system's privacy settings.
- **macOS**: check the Accessibility permission. After an update of an unsigned app you may have to remove it from that list and add it again.

## Build

With [Rust](https://rustup.rs):

| System | Command | Also needed |
|---|---|---|
| Windows | `packaging\windows\build.ps1` | MSVC build tools, [Inno Setup 7](https://jrsoftware.org/isdl.php) |
| macOS | `packaging/macos/build.sh` | Xcode command line tools |
| Linux | `packaging/linux/build.sh` | C compiler, pkg-config, ALSA headers |

For the app alone, `cargo run --release`. For a new version, change it in `Cargo.toml` and `res/app.rc`.

## License

Copyright 2026 Dmytrokain. [Apache License 2.0](LICENSE), the same as tinyasr: you may use, change and share this app, also commercially, as long as you keep the license and copyright notices and say what you changed.

What's included from others keeps its own licenses, listed in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).
