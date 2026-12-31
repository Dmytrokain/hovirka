# Trial: recording a conversation on Windows

2026-12-31, one Windows 11 computer, a webcam's microphone and a Bluetooth speaker. The recordings were deleted.

**Recognition of two sides at once** (12 minutes of Ukrainian speech, the sides taking turns, 4 threads):

- 52 times faster than real time; about 3 s of processor time for each minute.
- Memory stays at 78 MB, of which the model is 67. It doesn't grow with the length.
- The longest single step took 0.18 s, so a dictation during a recording would hardly notice.

**Sound of the computer** through cpal 0.18.2, an input stream on the default output device: works, no new dependency, also over Bluetooth (A2DP). Not tried: Bluetooth in the mode for calls (HFP), another output chosen in the middle, more than 16 seconds.

What the code must take into account:

1. **Nothing arrives while nothing plays.** No callbacks at all, not silence. The place of a sound must come from the clock, and gaps be filled, or the two sides drift apart.
2. **The microphone hears the speaker.** Without headphones the same sentences came out on both sides, nearly word for word. What the others said must be removed from "me", or everything is written twice.
3. The stream reported three overruns as playback began and went on by itself. They mustn't end the recording.
4. The first word of a side can be misheard; the lead-in of silence that dictation uses (`recog.rs`) is needed here too.
