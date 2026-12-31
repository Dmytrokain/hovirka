# Recording a conversation: microphone ("Me") and computer sound ("Others")

Researched 2026-12-31. Nothing was built, installed, played or recorded. "Source" means code read in `~/.cargo/registry`
(linked to docs.rs). "Claim" means a third party or seller says it and nobody here checked it.
GitHub limit: partway through, a hook blocked `gh` ("Agents don't touch GitHub"). A few GitHub pages had already been
read with the web reader; after the block, GitHub items come only from search summaries, marked "(summary)".

## Urgent, apart from the feature: macOS 13 to 14.1

**The released app probably does not start on macOS older than 14.2.** cpal 0.18.2 calls `AudioHardwareCreateProcessTap`
and `...DestroyProcessTap` directly from its ordinary input-stream code
([loopback.rs](https://docs.rs/crate/cpal/0.18.2/source/src/host/coreaudio/macos/loopback.rs),
[device.rs](https://docs.rs/crate/cpal/0.18.2/source/src/host/coreaudio/macos/device.rs)). The symbols appeared in 14.2, so
the loader refuses to start the program ([cpal PR 1481](https://github.com/RustAudio/cpal/pull/1481), open on 2026-12-31;
[cpal issue 1241](https://github.com/RustAudio/cpal/issues/1241), closed by documenting the floor, not by restoring it).
Every tag from v1.0.0 to v1.2.0 uses cpal 0.18.2; `Info.plist` promises 13.0; `build.rs` does no weak linking.
Not verified on a binary or an old Mac. To check on a Mac: `nm -m Hovirka.app/Contents/MacOS/hovirka | grep ProcessTap`
(a fix shows "weak external"). Likely fixes to try: `cargo:rustc-link-arg=-Wl,-weak_framework,CoreAudio`, a cpal release
with PR 1481, or raising the minimum to 14.2.

## 1. Windows

**What cpal does** ([wasapi/device.rs](https://docs.rs/crate/cpal/0.18.2/source/src/host/wasapi/device.rs),
[stream.rs](https://docs.rs/crate/cpal/0.18.2/source/src/host/wasapi/stream.rs)):

- Loopback exists: an input stream built on an output device gets `AUDCLNT_STREAMFLAGS_LOOPBACK`. The format must come from
  `default_output_config()`; `default_input_config()` fails on an output device.
- The default output is opened through auto-routing (`DEVINTERFACE_AUDIO_RENDER`,
  [Microsoft](https://learn.microsoft.com/en-us/windows/win32/coreaudio/automatic-stream-routing), Windows 10 1607+), and a
  change of the default also raises `StreamInvalidated`. That page does not mention loopback. Plan to rebuild the stream on
  any such error.
- It follows the **default (eConsole)** device only, not the "communications" device that call apps may use.
- A chosen (non-default) device gets no default monitor.
- It ignores `AUDCLNT_BUFFERFLAGS_SILENT`, whose data Microsoft says to
  [treat as silence](https://learn.microsoft.com/en-us/windows/win32/api/audioclient/ne-audioclient-_audclnt_bufferflags).
- Each packet's `capture` time is WASAPI's QPC position ([GetBuffer](https://learn.microsoft.com/en-us/windows/win32/api/audioclient/nf-audioclient-iaudiocaptureclient-getbuffer)).

**Nothing playing.** Loopback gets data only while something renders to the device
([van Eerde](https://matthewvaneerde.wordpress.com/2008/12/16/sample-wasapi-loopback-capture-record-what-you-hear/),
[NAudio](https://naudio.github.io/NAudio/docs/WasapiLoopbackCapture.html)): expect no packets, not zeros. So the timeline
must come from packet timestamps, with gaps filled by silence; never count samples. Event-driven loopback works from
Windows 10 1703 ([Microsoft](https://learn.microsoft.com/en-us/windows/win32/coreaudio/loopback-recording)). Protected (DRM)
audio may not be captured (same page).

**Bluetooth.** Windows 11 gives one output endpoint for both A2DP and HFP and switches when a microphone is opened or a
"communications" stream starts ([Microsoft](https://learn.microsoft.com/en-us/windows-hardware/drivers/bluetooth/bluetooth-classic-audio)).
Windows 10 can show separate Stereo and Hands-Free outputs (same page): a call on Hands-Free while the default is Stereo
would record silence. What a running loopback stream does across the switch is unknown.

**Process loopback** (`ActivateAudioInterfaceAsync`, `PROCESS_LOOPBACK`):

- "Exclude my own process tree" records all other sound, is not tied to any endpoint, and gives silence when nothing renders
  ([Microsoft sample](https://learn.microsoft.com/en-us/samples/microsoft/windows-classic-samples/applicationloopbackaudio-sample/)).
  That removes the wrong-device, device-change and own-sounds problems.
- Documented minimum: [build 20348](https://learn.microsoft.com/en-us/windows/win32/api/audioclientactivationparams/ns-audioclientactivationparams-audioclient_process_loopback_params),
  above every consumer Windows 10. [OBS says](https://obsproject.com/kb/application-audio-capture-guide) its capture of this
  kind works on Windows 10 2004+. So: try it, and fall back.
- cpal does not offer it. It needs the `windows` crate (MIT OR Apache-2.0, already in the tree through cpal).

**Advice.** Process loopback excluding Hovirka; if activation fails, cpal loopback of the default output (and of the
communications output when it differs). Minimum: Windows 10. Permission for computer sound: none found; the microphone as now.
Main risk: recording silence from the wrong device in the fallback.

## 2. macOS

**Taps against ScreenCaptureKit**

| | Core Audio process tap | ScreenCaptureKit |
|---|---|---|
| Version | API 14.2 ([Apple](https://developer.apple.com/documentation/coreaudio/capturing-system-audio-with-core-audio-taps)); cpal's maintainer says [his implementation works from 14.6](https://github.com/RustAudio/cpal/issues/1241) | audio from 13 |
| Permission | "System audio recording", asked on first recording ([Apple](https://developer.apple.com/documentation/coreaudio/capturing-system-audio-with-core-audio-taps)); key `NSAudioCaptureUsageDescription` | "Screen & System Audio Recording" |
| Monthly reminder | none, claim ([developer](https://github.com/PCcoding666/LCT/pull/16) (summary)) | macOS 15 asks monthly for screen recording ([9to5Mac, 2024](https://9to5mac.com/2024/08/14/macos-sequoia-screen-recording-prompt-monthly/)) |
| Indicator | purple dot, not shown as screen recording: claim ([seller](https://humla.team/blog/record-call-audio-without-screen-recording-mac)) | purple indicator |

- A refused tap gives no error, only silence, and there seems to be no public API to ask about the grant (claims:
  [project](https://github.com/nareshipme/Meetesh/pull/51) (summary), [author](https://dev.to/king_lu/my-mac-app-couldnt-hear-phone-calls-a-core-audio-tap-fixed-it-48f7)).
  The app must notice all-zero input and say where to allow it. Apple's [settings guide](https://support.apple.com/guide/mac-help/control-access-screen-system-audio-recording-mchld6aa7d23/mac)
  allows audio-only access.
- **Own certificate after an update.** macOS knows an app by its "designated requirement"; ad-hoc signing has none, and
  Apple's engineer advises a stable identity, [ideally Apple-issued](https://developer.apple.com/forums/thread/795739). A
  self-signed certificate that stays the same should keep the grant, but no source confirms it. The README already warns
  that Accessibility may need re-adding after an update. Trial: compare `codesign -d -r-` of two versions, then update.

**Does cpal do it? Yes, with traps** (source, [loopback.rs](https://docs.rs/crate/cpal/0.18.2/source/src/host/coreaudio/macos/loopback.rs),
[device.rs](https://docs.rs/crate/cpal/0.18.2/source/src/host/coreaudio/macos/device.rs),
[mod.rs](https://docs.rs/crate/cpal/0.18.2/source/src/host/coreaudio/macos/mod.rs)):

- It taps **one device** (the output's UID, stream 0), not all sound: a call app set to another output is missed.
- If that output device also has inputs (some USB headsets and interfaces), cpal **records its microphone instead**:
  `supports_input()` wins and no tap is made.
- It does not follow a new default output: the stream watches only "device alive", sample rate and overload.
- Its exclude list is empty, so Hovirka's own sounds are recorded.

**Bluetooth in a call.** When a headset dropped to HFP (16 kHz), another app's tap recording came out
[3 times too fast](https://github.com/silverstein/minutes/issues/1165) because it assumed 48 kHz (fixed in Minutes 0.30.5,
October 2026). Others report the tap going silent after the switch ([summary](https://github.com/scosman/Biscotti/pull/109)).
Listen for rate and format changes, rebuild, and watch for a stopped flow.

**Advice.** Own small **global tap** ("all processes except mine", private aggregate device), adapted from cpal's Apache-2.0
file, offered on **14.6+**; on older macOS hide the feature (or record the microphone only). Skip ScreenCaptureKit at first:
broader permission and monthly prompts. Crates, all already in the tree through cpal and permissive: `objc2-core-audio`
(Zlib OR Apache-2.0 OR MIT), `objc2-core-audio-types`, `objc2-core-foundation`, `objc2-foundation` (MIT); feature lists
not checked. Permissions: microphone and system audio. Main risk: silent recordings (refused grant, Bluetooth switch).

## 3. Linux

- The sound server's "monitor" source holds what a sink plays; `parecord -d @DEFAULT_MONITOR@` records it on PulseAudio and
  on PipeWire's Pulse layer (claim, [vendor guide](https://www.reline.so/blog/how-to-record-system-audio-on-linux)).
- The app builds cpal with no features, so only ALSA ([Cargo.toml](https://docs.rs/crate/cpal/0.18.2/source/Cargo.toml.orig)),
  which has no monitor listing. A route through ALSA's `pulse` device was not verified.
- cpal's `pulseaudio` feature lists all sources, monitors included, and records from a source
  ([mod.rs](https://docs.rs/crate/cpal/0.18.2/source/src/host/pulseaudio/mod.rs)); a sink cannot be opened as input, so pick
  `<default sink>.monitor`. It rests on [`pulseaudio`](https://crates.io/crates/pulseaudio) 0.3 (MIT, "native rust
  implementation of the protocol"). cpal's README asks for `libpulse-dev` anyway: check at build time.
- cpal's `pipewire` feature can capture a sink ([device.rs](https://docs.rs/crate/cpal/0.18.2/source/src/host/pipewire/device.rs)),
  but needs `libpipewire` 0.3.53+ to build and run.
- **Trap:** either feature changes `cpal::default_host()`. Device ids carry the host, so the saved microphone would stop
  matching. Keep ALSA explicitly for the microphone and use the new host only for the monitor.

**Advice.** `pulseaudio` feature, monitor of the default sink; no permission. Minimum: a PulseAudio or PipeWire-Pulse server;
MSRV 1.88 ([README](https://docs.rs/crate/cpal/0.18.2/source/README.md)). Main risk: distributions differ; plain ALSA cannot.

## 4. Echo: not writing their words twice

Without headphones the microphone hears the others. This is a common complaint:
[remote speaker appears twice](https://github.com/erlendfh/meetily/issues/3) (summary, a Meetily fork);
[echo cancel switched off for Bluetooth speakers taken for headphones](https://github.com/fastrepl/anarlog/issues/9253)
(summary, Anarlog). So do not decide by device type.

| Way | Facts | Note |
|---|---|---|
| [`sonora-aec3`](https://crates.io/crates/sonora-aec3) 0.3.0 | Pure Rust port of WebRTC AEC3, BSD-3-Clause (GPL-compatible), 130 KB crate; its [neural residual estimator is not ported](https://lib.rs/crates/sonora-aec3); "passes the C++ tests" is the [author's claim](https://github.com/dignifiedquire/sonora) (summary) | **First to try** |
| [`aec3`](https://crates.io/crates/aec3) 0.5.0 | Another Rust port, MIT OR BSD-3-Clause, 364 KB crate | Second choice |
| [`webrtc-audio-processing`](https://crates.io/crates/webrtc-audio-processing) 2.1.0 | Wrapper around the C++ code | Harder build on three systems |
| Windows system AEC | Choosing the reference device needs [build 22621](https://learn.microsoft.com/en-us/windows/win32/api/audioclient/nn-audioclient-iacousticechocancellationcontrol) | Depends on the driver |
| macOS VoiceProcessingIO | Echo cancel, but [lowers other apps' sound](https://developer.apple.com/videos/play/wwdc2023/10235/); a macOS 13 gap for the ducking setting (forum claim) | Touches the user's call; avoid |
| Compare texts | Drop a "Me" phrase that matches an "Others" phrase at about the same time | No dependency; a backstop |

**Advice.** Run AEC3 on the microphone with the computer sound as reference, after time alignment, then compare texts as a
backstop. Text comparison alone is likely weak: a quiet copy mixed with one's own voice is recognized differently. Binary
size, CPU time and the effect on recognition are unmeasured.

## 5. Drift over an hour

Two devices have two clocks. The difference is difference-in-ppm times 3600 s: 10 ppm is 0.04 s, 100 ppm is 0.36 s, the
250 ppm used as an example in a [patent](https://image-ppubs.uspto.gov/dirsearch-public/print/downloadPdf/7970086) is 0.9 s.
Typical values for these devices were not found.

- For timestamped text: place every packet by its `InputCallbackInfo` capture time (QPC on Windows, host time on macOS,
  from the sources above). Both channels then share one clock and drift does not add up.
- For AEC: resample one stream to the other's measured rate ([estimate, then resample](https://arxiv.org/html/2507.05399v1)),
  and fill gaps with silence.
- On macOS an aggregate device can compensate drift itself; cpal turns it on for the tap only. Putting the microphone into
  the same aggregate is an option to try.
- A Meetily contribution says its mixer pairs the two by buffer position, not time
  ([summary](https://github.com/lumiqstack/meetily/pull/26)): the mistake to avoid.

## 6. Who of the "Others" speaks (only whether it is possible later)

Yes, offline, after the call.

| Model | Size | License |
|---|---|---|
| pyannote segmentation 3.0 (finds turns) | [5.7 MB, 1.5 MB int8](https://k2-fsa.github.io/sherpa/onnx/speaker-diarization/models.html) | [MIT](https://huggingface.co/pyannote/segmentation-3.0) (Hugging Face asks to accept terms) |
| WeSpeaker ResNet34-LM (voice print) | [26.5 MB](https://huggingface.co/csukuangfj/speaker-embedding-models/tree/main) | [CC BY 4.0](https://huggingface.co/Wespeaker/wespeaker-voxceleb-resnet34-LM) |
| WeSpeaker CAM++ | [29.3 MB](https://huggingface.co/csukuangfj/speaker-embedding-models/tree/main) | [Apache 2.0](https://huggingface.co/Wespeaker/wespeaker-voxceleb-campplus-LM) |
| reverb-diarization-v1 | 9.1 MB | [non-commercial only](https://k2-fsa.github.io/sherpa/onnx/speaker-diarization/models.html): not usable |

Quality: the ResNet34 card shows [0.7 to 2.0 % verification error](https://huggingface.co/Wespeaker/wespeaker-voxceleb-resnet34-LM)
on VoxCeleb, but whole diarization is much worse: pyannote 3.1 reports [8 to 50 % error](https://huggingface.co/pyannote/speaker-diarization-3.1)
by benchmark (AMI meetings 19 to 22 %). Call audio after codecs was not tested by anyone found. These need an ONNX runtime
or a port; that cost was not measured.

## 7. Law and courtesy (not legal advice)

US federal law lets a party to a conversation record it
([18 U.S.C. 2511(2)(d)](https://www.law.cornell.edu/uscode/text/18/2511)), but several states require everyone's consent
([list, secondary](https://en.wikipedia.org/wiki/Telephone_call_recording_laws)). Germany punishes unauthorized recording of
non-public speech, up to three years ([§ 201 StGB](https://www.gesetze-im-internet.de/stgb/__201.html)). The GDPR does not
apply to a [purely personal or household activity](https://gdpr-info.eu/art-2-gdpr/); work calls are not that. In Poland,
legal press says recording a talk one takes part in is not the crime of art. 267, though civil claims remain
([secondary](https://www.gazetaprawna.pl/prawnik/prawo-cywilne/artykuly/11241813,rejestrowanie-rozmow-z-ukrycia-kiedy-prawo-pozwala-na-nagrywanie-be.html)).
For Ukraine the sources found disagree ([one says all parties](https://www.recordinglaw.com/uk/world-laws/world-recording-laws/ukraine-recording-laws/));
the official text of art. 163 could not be opened. Similar apps put the duty on the user:
[Granola](https://docs.granola.ai/help-center/consent-security-privacy/getting-consent) offers an automatic chat notice and
faces a [class action](https://natlawreview.com/article/ai-meeting-tools-face-wiretapping-wake-call) (unproven);
[Meetily](https://meetily.ai/bot-free) says hiding the recorder does not remove the need for consent. A short line before
the first recording, "tell the others you are recording", fits all of these.

## 8. How other open programs do it

| Program | Capture | Reported trouble |
|---|---|---|
| Meetily (MIT, [its site](https://meetily.ai/bot-free)) | CoreAudio tap, WASAPI loopback, PipeWire/PulseAudio; mixes both into one | Echo twice (above); no gap handling on the Mac tap ([summary](https://github.com/lumiqstack/meetily/pull/26)); loopback format on Windows ([issue 998](https://github.com/Zackriya-Solutions/meetily/issues/998), summary) |
| Anarlog, formerly Hyprnote (MIT, [its site](https://anarlog.so/about/)) | Tap, WASAPI, PulseAudio monitor, with echo cancel ([secondary](https://deepwiki.com/fastrepl/hyprnote/4.1-audio-capture-system)) | Speaker echo ([9253](https://github.com/fastrepl/anarlog/issues/9253)); a device-change loop that captured nothing on macOS 15.7 ([PR 1654](https://github.com/fastrepl/hyprnote/pull/1654)); audio lost when the Pulse server died ([PR 8570](https://github.com/fastrepl/anarlog/pull/8570)), all summaries |
| Minutes (license not checked) | CoreAudio tap in the app | Bluetooth HFP speed bug ([1165](https://github.com/silverstein/minutes/issues/1165)) |

Lessons: keep two channels; write to disk as you go and keep what there is when a stream dies; show a level meter for
"Others", so silence is seen during the call, not after.

## Recommendation

| System | Way | Minimum | Permissions | New dependencies | Main risk |
|---|---|---|---|---|---|
| Windows | Process loopback excluding self; fallback cpal loopback | Windows 10 (process loopback: 2004+, claim) | microphone | `windows` (MIT/Apache) | silence from the wrong device |
| macOS | Own global Core Audio tap | 14.6 | microphone, system audio | objc2 crates above | silent tap; grant after update |
| Linux | cpal `pulseaudio`, default sink's monitor | PulseAudio or PipeWire-Pulse | none | `pulseaudio` (MIT) | server differences |
| All | `sonora-aec3`, then text comparison | | | BSD-3-Clause | recognition quality untested |

Design point to settle: the README promises "Audio is never saved". Process in pieces as it arrives, or say clearly that a
temporary file exists and when it is deleted.

## Only a trial can tell

1. macOS 13 to 14.1: does 1.2.0 start at all (or `nm -m` as above)?
2. Windows 10 (19045): does process loopback activate, and what format does it accept?
3. Windows: silence, unplugging a headset, changing the default mid-recording, a Bluetooth headset joining a call.
4. Real calls in Zoom, Teams, Meet, Telegram, Discord on non-default devices: is "Others" there?
5. macOS: the prompt and indicator as the user sees them; AirPods switching to HFP; the grant after an update.
6. Echo on laptop speakers: recognition with no AEC, AEC3, and text comparison only.
7. Real drift between this user's microphone and output over one hour.
8. Linux: build of the `pulseaudio` feature without `libpulse-dev`; monitor capture under PipeWire.
