# Holding Pattern backlog status

Updated December 10, 2026 at 6:08 PM EST. **11 of 26 milestones complete.** Work paused at the requested **30% weekly usage** cutoff. [Full backlog](BACKLOG.MD)

**Current checkpoint.** With transport stopped, **Immediate** scene recall restores the stored written phrases for editing. Copying a scene in the web editor carries its phrases along. Copying a mixer-only scene clears the destination’s old phrases.

**Verified.** On desktop and Flipper OS 2517, the web editor copied slot 2 to slot 1, the panel restored notes 36 and 48, and the saved project retained both phrases with the transport stopped. All 240 workspace tests, formatting, Clippy and license checks passed. The ARM64 AppImage and source archive passed checksum verification. A clean guest launched the release at 256 × 144 with sound. Native playback had zero underruns in 746 callbacks. [Verification evidence](docs/Verification.md#individual-written-phrase-recall-with-transport-stopped)

| Area | Complete |
| --- | ---: |
| P0 · Compose, play and recover an ensemble | 5 / 11 |
| P1 · Transform, arrange and record | 4 / 6 |
| P2 · Additional interfaces | 0 / 3 |
| P3 · UI/UX and playability | 1 / 2 |
| Engineering and release evidence | 1 / 4 |

**Resume here.** Implement individual recall while the transport is running. Use the audio clock to switch each instrument on its outgoing cycle boundary after the selected recall time. Test replacement of a pending recall and editing a track after it has switched. Then cover manual and routed scene transitions. See the existing [chain regression and emulator evidence](docs/Verification.md#written-patterns-in-scene-chains).

Physical-device storage, MIDI, touchpad, audio, voice limits and GPIO acceptance still require hardware.
