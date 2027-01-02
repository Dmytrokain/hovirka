<p align="center"><img src="res/icon-512.png" width="112" alt=""></p>

<h1 align="center">Hovirka</h1>

<p align="center"><b>Hold a key, speak, release. Your words are typed at the cursor, in any program.</b><br>
Offline, private and free. 94 languages, with punctuation.</p>

<p align="center"><sub><i>Hovirka</i> (говірка) is Ukrainian for a local way of speaking.</sub></p>

<p align="center">
<a href="../../releases/latest"><img src="https://img.shields.io/github/v/release/Dmytrokain/hovirka?label=download&color=0a84ff" alt="Latest release"></a>
<img src="https://img.shields.io/badge/Windows%20%C2%B7%20macOS%20%C2%B7%20Linux-555" alt="Windows, macOS and Linux">
<img src="https://img.shields.io/badge/works-offline-30d158" alt="Works offline">
<a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-555" alt="GPL-3.0"></a>
</p>

<p align="center"><a href="README.uk.md">Українською</a> · <a href="#install">Install</a> · <a href="#how-it-compares">Compare</a> · <a href="#how-it-works">How it works</a></p>

https://github.com/user-attachments/assets/e275d18b-7972-42ed-9bd6-6914c4bceed1

## Why Hovirka

<table>
<tr>
<td width="33%" valign="top">

### ⚡ Fast
The text is ready **0.05 to 0.3 s** after you let go of the key. It is recognized while you speak, so only the last words are left.

</td>
<td width="33%" valign="top">

### 🔒 Private
Your voice **never leaves the computer**. No account, no cloud unless you ask for it, and it works on a plane too.

</td>
<td width="33%" valign="top">

### 🌍 94 languages
Ukrainian, Polish, Arabic, Hindi and many more, **with punctuation and capitals**. Strongest where big companies offer least.

</td>
</tr>
<tr>
<td valign="top">

### 🎯 No guessing
Each language has **its own key**. Nothing has to detect the language, so nothing can guess wrong.

</td>
<td valign="top">

### 🪶 Light and native
One small program in Rust, with no browser or Python inside. A **native menu bar app on macOS**. About 65 to 85 MB of memory.

</td>
<td valign="top">

### 💸 Free, no limits
No subscription, no words-per-week cap. Open source under **GPL-3.0**.

</td>
</tr>
</table>

## How it compares

| | **Hovirka** | Windows voice typing | Cloud services | Apps built on Whisper |
|---|:---:|:---:|:---:|:---:|
| Works offline | ✅ | [❌](https://support.microsoft.com/en-us/windows/use-voice-typing-to-talk-instead-of-type-on-your-pc-fec94565-c4bd-329d-e59a-af033fa5689f) | ❌ | ✅ |
| Your voice stays on the computer | ✅ | ❌ | ❌ | ✅ |
| Live words while you speak | ✅ | ✅ | Some | ❌ [30-second windows](https://github.com/openai/whisper#python-usage) |
| Download | **30–40 MB** per language | none | the app | [75 MB – 2.9 GB](https://github.com/ggml-org/whisper.cpp/blob/master/models/README.md) |
| Speed depends on | your processor | your connection | your connection | your graphics card and model |
| Price | **free** | free | often a subscription | varies |

This compares how they work; we haven't timed the others side by side.

### Accuracy

<p align="center"><img src="docs/accuracy.svg" width="720" alt="Word error rates: Ukrainian 6.5 for tinyasr against 12.9 for Apple Dictation; Polish 7.0 against 11.9 to 12.8; Arabic 5.0 against 19.1; Hindi 10.4 against 26 to 31; English 7.8, German 7.7 and Spanish 5.7, where Apple Speech is slightly ahead"></p>

These are the word error rates [published by tinyasr's author](https://github.com/dkaraush/tinyasr#models). In Ukrainian it makes **half as many mistakes as Apple Dictation**. In the largest languages, Apple's newest recognizer is slightly ahead, but it only runs on Apple devices.

<details>
<summary><b>When something else suits you better</b></summary>

- You want **every** text rewritten, without asking or paying for an API key. This app types what you said, and [rewrites it only on request](#rewriting-with-ai). Some cloud services always do.
- You **mix languages** in one sentence. Here each dictation is in one language.
- You need the **highest accuracy at any price**, for example to transcribe noisy recordings. Large models on a graphics card or in the cloud may do better.

</details>

## Install

Download the file for your system from the [latest release](../../releases/latest).

| System | How |
|---|---|
| **macOS 14.6+** | Open `Hovirka.dmg` and drag the app to Applications. The first setup asks for **Accessibility** (to see the keys and type) and the **microphone**. |
| **Windows 10 / 11** | Run `Hovirka-Setup.exe`. No administrator rights needed. |
| **Linux (X11)** | Install the `.deb`, or unpack the `.tar.gz` into `/`. It needs `curl`. |

> [!NOTE]
> The programs aren't signed yet, so the system warns the first time. On **Windows** choose **More info → Run anyway**. On **macOS**, if it refuses to open, allow it in **System Settings → Privacy & Security**.

On first start you choose your languages, and can check that the microphone hears you. Each language is downloaded once, 30 to 40 MB.

<p align="center"><img src="docs/setup.png" width="440" alt="First-run setup: two permissions, then languages, then a try"></p>

## Use

**Hold** the key of a language, **speak**, **release**. That's all.

<p align="center"><img src="docs/demo.gif" width="860" alt="Holding Right Option and speaking: the words show live at the bottom of the screen over a wave, and on release they are typed into the note"></p>

| | First key | Second key |
|---|---|---|
| **macOS** | Right Option ⌥ | Right Command ⌘ |
| **Windows, Linux** | Right Ctrl | Right Alt |

**To choose another**, click a key in the settings, under **Languages**, and press the one you want, or several together, such as Ctrl + Alt + Space. The app says if a key can't be used, or if another language has it.

<p align="center"><img src="docs/label.png" width="640" alt="Two lines of dictated text on a soft navy cloud, with a cyan wave and the language and key beside it"></p>

- **While you speak** the words show at the bottom of the screen. The newest line is the larger one, and its last word stays dim while it may still change. What the app will follow instead of typing, such as "new line", is in another color. The wave moves with your voice, so you can see the microphone hears you. What gets typed is a second, more accurate pass.
- **Pressing another key** while holding cancels, so shortcuts and AltGr characters keep working.
- **The menu bar or tray icon** moves while the app listens and works. A click opens the languages with their keys, the microphone, the last three texts to copy, a switch to pause, and the settings. On Linux it's a menu with fewer of these. The texts are kept in memory only, until you quit. Until you've found your way around, it also shows a tip now and then.
- **In the settings**, the box above the menu finds any setting by a word, and simple switches work right in the results.
- **To see what else it can do**, open the settings, under **Help**: a list of every feature, where a click takes you to its settings, and a short **tour** that plays the main ones and lets you try them.

<table>
<tr>
<td width="38%" align="center"><img src="docs/popover.png" width="300" alt="The menu bar panel: a switch, the keys and their languages, the last text"><br><sub>Menu bar panel</sub></td>
<td width="62%" align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/settings-dark.png"><img src="docs/settings-light.png" width="420" alt="Settings: languages with their keys, microphone, live words, open at login, permissions and storage"></picture><br><sub>Settings</sub></td>
</tr>
</table>

### More ways to dictate

All of these are off until you switch them on in the settings, under **Dictation**; the undo key is under **Languages**:

| | What it does |
|---|---|
| **Hands-free** | Tap a language's key twice quickly, then speak without holding it. Press it once more to finish. Another key cancels, and a forgotten recording stops after 10 minutes. |
| **Spoken commands** | Say "new line" or "new paragraph" with a short pause around it, or only "undo that". In Ukrainian, English, Russian, Polish, German, Spanish and French. |
| **Leave out "um"** | Sounds of hesitation aren't typed, in the same seven languages. |
| **Undo key** | Deletes the last dictation, then the one before it. Only while that's safe: if you have typed, clicked or changed windows since, it does nothing. |

### Signs that it's there

Under **Dictation**, in **Presence**, each with a switch of its own:

| | What it does |
|---|---|
| **Say hello** | A short card by the icon as the app starts, with the key to hold. |
| **Moving icon** | The icon shows when it listens, recognizes, or asks the AI. It stays still if the system's animations are off. |
| **Sounds** | Short and quiet: as you start, when the text is typed, and if something is wrong. Drops, gentle, wood, or off. |
| **Milestones** | Now and then a card tells how many words you have dictated. |

A check mark shows on the label once the text is typed, an orange spark while the AI works, and problems are red.

### Your own words

In the settings, under **Words**, add names and terms the app gets wrong:

| You add | What it does |
|---|---|
| `Mahayana` | The app listens for this word, and always spells it your way. |
| `GitHub`, which sounds like `гітхаб` | Whenever it hears `гітхаб`, it types `GitHub`. Also good for abbreviations. |

Listening for a word is a hint, not a guarantee. If it still comes out wrong, see what the app types instead, and add that as how it sounds. Other forms of a word, such as plurals or Ukrainian cases, are added on their own. On Windows and macOS you can also press **Fix a word** under the last text in the panel: it offers to remember the word, and its Ukrainian cases. A list can be pasted, with one entry in each line, also as `гітхаб = GitHub`. The app listens for about 60 words, the last ones in the list first; the spelling works for all of them.

### Slang

Ready lists of words, under **Slang**: IT, games, youth and internet, and military for Ukrainian; tech, games, internet and business for English. All are off until you switch one on, and each works only while its language is dictated.

Open a set to see its words, leave some out, or add your own, which work while the set is on. In the Ukrainian IT and games sets you choose how borrowed words are written: `пул-реквест` or `pull request`. If a word is also in your own list, your list wins. The words of the sets share the 60 that the app listens for, after yours, so one or two sets at a time work best.

### Snippets and app rules

Under **Snippets** and **Apps**, each in a row of its own:

| | You add | What it does |
|---|---|---|
| **Snippets** | "my signature" → "Best regards, Olena" | Say the phrase, and the longer text is typed. It can have several lines. |
| **App rules** | `telegram`, and what to change there | How to type in one program: without the last full stop, without the first capital, or on one line. |

You choose a program from those that are open, or type its name: it goes by the name of its `.exe` on Windows, its app name on macOS, and its window class on Linux, such as `TelegramDesktop`.

### Rewriting with AI

Off until you switch it on in the settings, under **AI**, and choose who rewrites:

| | What it needs | Where the text goes |
|---|---|---|
| **Claude** | Your API key from [platform.claude.com](https://platform.claude.com) | Anthropic |
| **GPT** | Your API key from [platform.openai.com](https://platform.openai.com) | OpenAI |
| **Other server** | The address and the model of a server that understands OpenAI's format, such as [Ollama](https://ollama.com). A key only if it asks for one | That server. With one on your own computer, the text stays there |

Then end a dictation with a request:

| You say | What is typed, for example |
|---|---|
| "The report will be late. **Hovirka, make it friendlier.**" | Just a heads-up: the report will take a little longer! |
| «Звіт буде завтра. **Говірка, переклади англійською.**» | The report will be ready tomorrow. |

- You can ask for a tone, a shorter text, corrections or a translation, in the same seven languages as the spoken commands.
- **Your own styles.** Give a way of writing a name, such as "for customers", and describe it: "Politely and short. Keep names and dates." Then say "Hovirka, for customers". **Try it** shows what the service makes of an example. A name works in the language you wrote it in.
- **You can call the app something else**, such as Jarvis: write it under **Its name**, and say it once in each of your languages, so that the app learns how it's heard. Choose a name that doesn't come up in ordinary talk. "Hovirka" keeps working.
- **Only that dictation's text is sent**, and with Claude or GPT you pay them for it. The app looks for the request on your computer, and only at the end of what you say. Snippets are left out of what is sent.
- The undo key brings back what you said; pressed again, it deletes that too.
- If there is no answer, what you said is typed, and the app tells you why. If you switch windows meanwhile, nothing is typed there: the text is kept as the last text.
- A server on the internet needs an `https://` address. Plain `http://` works only on your computer and in your own network, where others could then read the text and the key; the settings say so.
- In a terminal the answer is typed as one line, as a line break would run it. The terminals inside editors such as VS Code can't be told apart.
- The keys are kept by the system, a separate one for each service: in the Credential Manager, the Keychain, or on Linux the Secret Service, which needs `secret-tool` (the package `libsecret-tools` or `libsecret`). The key of your own server is only ever sent to the address you saved it for.

### Conversations

Hovirka can write down a whole conversation: an online call in any program. Open **Conversations** from the panel and press **Start recording**.

- **Who said what.** What the microphone hears is you; what the computer plays is the others. Several people on the other side aren't told apart. Without headphones, the echo of the others is taken out of your microphone.
- **The language** is detected for each phrase, among the languages you have keys for, or is the one you choose.
- **On your computer.** The recognition works offline, and **the sound is never kept**, only the text. You choose how long: until you delete it, 30 days, or until Hovirka quits.
- **Afterwards** you can correct the words, name the conversation and the others, copy it, or save it as a file.
- **Tidy up the text**, only if you ask for it: AI joins sentences that the pauses broke, and mends the punctuation and clear mistakes. What was written down stays beside it. The text goes to the same service as for a summary.
- **A summary**, only if you ask for one: always what it was about in short and the key points, and, if there was any, what was agreed and who has to do what. For this the text goes to the service chosen under **AI**, and the summary is always marked as made by AI.
- **While it records** the icon has a red dot, and you can close the window, pause, and dictate as always. A pause closes the microphone.
- **Tell the others** that you record: in many countries the law asks for it. The window has a message ready to copy.

macOS asks once to allow recording the computer's sound. Linux needs PulseAudio, or PipeWire with its PulseAudio server, as most desktops have.

### Make it yours

In the settings, under **Look**, with a preview of every change:

- **Theme**: Night, Ember, Forest, Paper or High contrast. It colors the words on screen, and the buttons in the app's windows.
- **Words on screen**: the color, the size, one to three lines, a soft or a solid background, and one of six places. The wave, and the language and key beside it, can be left out.
- **Windows**: light, dark or like the system, and their language: English, Ukrainian or like the system. The language you dictate in doesn't depend on it.

**It keeps itself up to date.** Once a day the app asks GitHub whether there is a new version of it: macOS and Windows ask before installing it, and on Linux you get a message with the address. Updates are signed, so the app installs only ones made here. Newer speech models come only with a new version of the app, which then downloads them and checks their SHA-256; a short note on screen tells you when that happened.

## How it works

```
hold key ─► microphone ─► 16 kHz mono ─┬─► live pass ─────► words on screen
                                       └─► accurate pass ─► release key ─► text typed at the cursor
```

1. **Key.** A hotkey goes down and recording starts at once. Its language is known from the key.
2. **Microphone.** It's opened only now and closed soon after release: 0.04 s later if you had already stopped speaking, up to 0.15 s later if not, so the last word isn't cut. Holds under 0.3 s count as an ordinary key press.
3. **Resampling.** The sound is mixed to mono and converted to the 16 kHz that tinyasr needs, with a windowed-sinc filter.
4. **Two passes while you speak.** tinyasr's streaming `Session` makes the live words, about every 0.3 s. Its `Transcription` makes the final text sentence by sentence, so only the end is left on release: within 0.16 s on a desktop PC, 0.5 s on a single core.
5. **Typing.** Once no Ctrl, Alt or Shift is down, the text is typed as if on the keyboard. The clipboard isn't touched. The model's own line breaks become spaces, and those you ask for are typed as Shift+Enter, so Enter can't send a half-finished message.

<details>
<summary><b>Languages, and why dictation has no automatic detection</b></summary>

tinyasr recognizes one language at a time and never guesses it. It does come with a separate detector, *tinylid*, which this app uses only for [conversations](#conversations). For dictation it doesn't, on purpose:

- **Speed.** Detection has to hear some speech before recognition can start, which delays both the live words and the final text.
- **Accuracy.** A short phrase often isn't enough to tell similar languages apart, and a wrong guess ruins all of it.

A key per language costs no time and can't guess wrong. All chosen models stay in memory, so switching languages is instant; each file takes about 50 MB.

The models are in 37 files, some with several languages. `src/langs.rs` lists 94 languages and variants, such as Serbian in two scripts or regional Arabic, with each file's size and SHA-256. Languages in the same file share one download and one model in memory. English is in several files, so it uses the one another chosen language needs anyway. A download that doesn't match its checksum is thrown away.

The app never takes newer models by itself. They are copies of tinyasr's files, kept in this repository's `models` release. A new version of the app may list newer ones; it then downloads the ones you use, and replaces the old ones only if the checksum matches.

</details>

<details>
<summary><b>What it's built on, and what was added</b></summary>

| Project | Used for |
|---|---|
| [tinyasr](https://github.com/dkaraush/tinyasr) by dkaraush (Apache 2.0) | All speech recognition: the engine, unmodified in `vendor/tinyasr`, and the models. Zipformer-type networks with 4-bit weights that run on the CPU. |
| [Silero VAD](https://github.com/snakers4/silero-vad) (MIT) | Finding where there is speech. Part of the program (2 MB). |
| [cpal](https://github.com/RustAudio/cpal) | The microphone, and the sounds, on every system |
| SwiftUI | The menu bar panel, setup and settings on macOS |
| [egui / eframe](https://github.com/emilk/egui) | The same windows on Windows and Linux |
| windows-sys, objc2, x11rb, ksni, cosmic-text | Calling each system, and drawing the label's text |
| [Inter](https://github.com/rsms/inter) (OFL 1.1) | The label's font, part of the program |
| [Sparkle](https://sparkle-project.org) and [WinSparkle](https://winsparkle.org) (MIT) | Updates of the app on macOS and Windows |

tinyasr is a library: it turns audio into words, and has no desktop program. **Added here:** hold-to-talk keys, microphone capture and resampling, running both passes together, typing into other programs, the live label, the menu bar and tray, settings, model downloads and updates, and the installers.

A few small corrections are made to what tinyasr returns. It gets 0.3 s of silence before your speech, because otherwise it sometimes lost the first word when people spoke at once, and 0.5 s after it, because otherwise it lost a short phrase whose key was let go at once. And a doubled full stop after Japanese or Chinese sentences is removed.

</details>

<details>
<summary><b>Code structure</b></summary>

| File | What it does |
|---|---|
| `src/controller.rs`, `src/controller/` | What happens when, the same on every system: typing and undoing, what the label shows, opening the windows |
| `src/keys.rs` | Hold-to-talk and hands-free logic, and the available hotkeys |
| `src/audio.rs` | Microphone and resampling |
| `src/meter.rs` | The check of the microphone: how loud, and whether you're heard |
| `src/sounds.rs`, `src/icon.rs`, `src/presence.rs` | The sounds, the moving icon, the greetings and the cards |
| `src/label.rs`, `src/label/` | Drawing and animating the label, the same on every system |
| `src/look.rs` | The themes, and how the label looks |
| `src/recog.rs` | Loading models, the live pass and the final pass |
| `src/langs.rs`, `src/models.rs` | The list of languages; downloading, checking and updating models |
| `src/words.rs` | Your own words: hints for the model, and their spelling |
| `src/slang.rs`, `res/slang/` | The ready sets of slang, and what the user chose in them |
| `src/text.rs`, `src/text/` | What happens to the text before it's typed: hesitation, spoken commands, snippets, app rules |
| `src/undo.rs`, `src/learn.rs` | Taking back the last text; learning words from corrections |
| `src/cloud.rs` | Rewriting with Claude, GPT or a server of your own: the only place that sends what you said |
| `src/api_key.rs` | The API keys, and which address each may go to |
| `src/hear.rs` | Learning how the name you gave the app is heard |
| `src/demo.rs`, `src/tour_window.rs` | What the tour plays, the same on every system; its window on Windows and Linux |
| `src/features.rs` | The list of what the app can do, and the tips |
| `src/tr.rs`, `res/ui/` | The language of the windows and messages, and the Ukrainian texts |
| `src/accept/` | Tests that say what the app must do, as agreed for each version |
| `src/settings.rs` | The settings file |
| `src/settings_window.rs`, `src/settings_window/` | The windows on Windows and Linux, a file for each section |
| `src/platform/` | Everything that differs between systems; `macos/ui/` is the SwiftUI part, and `macos/bridge/` what it asks of the app |
| `src/cli.rs` | The command line. Built with `--features checks`, it also has checks without the hotkeys, such as `--live uk speech.wav`, `--type TEXT` or `--mic-test` |

Keys, microphone, recognition and the label each have their own thread, so none holds up another. The label is redrawn 60 times a second (30 on Linux), only while it is visible. On Windows and Linux the settings window is a separate process: it saves a file, and the running app notices.

</details>

<details>
<summary><b>What is done differently on each system</b></summary>

| | Windows | macOS | Linux (X11) |
|---|---|---|---|
| Seeing the keys | Low-level keyboard hook | Event tap | XInput 2 raw events |
| Hiding F-keys from other programs | The hook swallows them | The tap swallows them | Key grab |
| Typing | `SendInput` with Unicode | `CGEvent` with Unicode | XTEST |
| Showing the label | Layered Win32 window | AppKit panel | X window; solid background without a compositor |
| Icon | Notification area | Menu bar | StatusNotifierItem |
| Start at sign-in | `Run` registry value | LaunchAgent | Autostart `.desktop` file |
| Only one copy | Mutex | Socket | Socket |

**Windows**
- Right Alt on layouts with AltGr also sends a made-up Left Ctrl. It's ignored, or each dictation would cancel itself.
- Pressing and releasing Alt alone opens a program's menu. A meaningless key press in between prevents it.
- Windows doesn't let ordinary programs type into ones running as administrator.
- The C runtime is built in, so nothing else has to be installed.

**macOS**
- Seeing keys and typing both need the Accessibility permission. If it's given while the app runs, the hotkeys start working without a restart.
- Modifier keys are read from the event flags, which have separate bits for left and right: that's how Right Option is told from Left Option.
- One typing event holds 20 UTF-16 units, so text is sent in pieces that never split a character.

**Linux**
- X11 can only press keys, not send characters. The characters needed are put on keys the layout leaves empty, pressed, and emptied again. This works for any script and layout.
- **Wayland** deliberately keeps programs from seeing each other's keys and typing into each other. The app says so when it starts there. Proper support would go through the desktop's GlobalShortcuts and RemoteDesktop portals, and isn't written yet. Until then, choose an X11 session where your system offers one.
- GNOME shows tray icons only with an extension. Start the app again to reach the settings.

</details>

## Privacy

- The microphone is open **only while you dictate**, while you check it with **Test** in the settings or the first setup (20 seconds at most), or for three seconds after you click "Say it". Audio is never saved.
- The last three texts are kept in memory only. For the milestones the app saves **how many** words you dictated, not which ones.
- To notice the hotkeys the app sees key presses, but **doesn't store them**.
- By itself the app only connects to **GitHub**: downloading the languages you choose, and once a day asking whether there is a newer version of the app. Nothing about you or what you say is sent there.
- If the app **crashes**, it shows a report: the version, the system, and where in the code it failed, without your words. It goes nowhere unless you press **Report on GitHub…** and send the message yourself; there everyone can see it.
- If you switch on [rewriting](#rewriting-with-ai), the **text** of a dictation that ends with a request goes to the service you chose: **Anthropic**, **OpenAI** or your own server. Your voice doesn't, and neither do your other dictations. How long it's kept: [Anthropic](https://privacy.claude.com/en/articles/7996866-how-long-do-you-store-my-organization-s-data), [OpenAI](https://developers.openai.com/api/docs/guides/your-data).

## If nothing is typed

- **"This language isn't downloaded yet"**: open the settings and wait for **Ready**.
- **"Microphone is silent"**: check that it isn't muted, and that apps may use it in the system's privacy settings.
- **macOS**: check the Accessibility permission in System Settings → Privacy & Security. After installing a new version you may have to remove the app from that list and add it again.

## Build

With [Rust](https://rustup.rs):

| System | Command | Also needed |
|---|---|---|
| Windows | `packaging\windows\build.ps1` | MSVC build tools, [Inno Setup 7](https://jrsoftware.org/isdl.php) |
| macOS | `packaging/macos/build.sh` | Xcode command line tools |
| Linux | `packaging/linux/build.sh` | C compiler, pkg-config, ALSA headers |

For the app alone, `cargo run --release`. For a new version, change it in `Cargo.toml` and `res/app.rc`, build it, run `packaging/models.sh` to put any new speech models on GitHub, and run `packaging/release.sh` on the Mac that has the update key: it signs the files, writes the update feeds, and with `--publish` makes the GitHub release that installed apps update from.

## License

Copyright 2026 Dmytrokain. [GNU General Public License 3.0](LICENSE): you may use, change and share this app, also commercially. If you share it, changed or as a part of another program, you have to share the source code under the same license, keep the copyright notices and the [NOTICE](NOTICE) file, and say what you changed. Versions before 1.1 were released under the Apache License 2.0 and stay under it.

The speech recognition, both the engine and the models, is [tinyasr](https://github.com/dkaraush/tinyasr) by dkaraush, Apache License 2.0. Its models were trained mainly on [YODAS v3](https://huggingface.co/datasets/espnet/yodas3) by ESPnet, CC BY 3.0. This app is an independent project, not made or endorsed by tinyasr's author.

What's included from others keeps its own licenses, listed in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).
