# Holding Pattern as a live instrument

Design baseline · December 21, 2026 · reviewed against main at `c2ba6b3`. The gap analysis below describes the instrument before this implementation.

**A player should be able to make a second bass line, bring the first one back halfway through a bar, in time with the kick, and keep the kick playing through the whole exchange.** That is the acceptance test for this overhaul. Jam already gets the first riff under the fingers. The missing pieces are a sound control that belongs to each instrument, a history of playable loops, and a clear way to conduct them. Keep the sequencer, matrix and library available for deliberate editing. A first session should need none of them.

## What Figure contributes

| Observation from the supplied Figure research | Decision for Holding Pattern |
| --- | --- |
| Instrument and task are independent choices. Bass stays Bass when the player moves between Pattern and Tweaks (p. 3). | Carry track identity, sound and playhead across Jam, Omnichord, Loops and Track setup. Returning from an editor takes one Back press and restores the same instrument. Loading a song should normally return to its performance surface. |
| Rhythm has a visible shape. Horizontal melodic motion picks a scale degree and the vertical destination depends on the patch (pp. 4–5). The research does not identify Figure’s rhythm algorithm. | Keep our Euclidean density and show its actual hit positions. Name Y on the playing surface. Two bass presets can have different gestures even when they use the same scale. |
| Audition, transport and writing are separate. Later Figure versions arm recording; the pad can sound while stopped. Replacement, erase and revert have explicit targets (p. 6). | Touch always auditions. PTT explicitly captures. Ordinary capture creates another loop. Put destructive editing behind a named action with Undo. |
| A Tweaks group can move multiple sound parameters, including delay, and record continuous movement. Mixer mute has a separate job (p. 7). | Give each track one named Y macro with one useful assignment out of the box. Preserve continuous sweeps through held notes. Separate stopping a loop from silencing a channel. |
| Figure could change a recorded performance by changing its rhythm wheel. Later versions offered multiple song lengths (pp. 1, 4, 8). | Start with faithful replay of what the player heard. Use density changes to audition the *next* riff. Offer “Re-rhythm a copy” later, if it tests well. A fixed one-bar starter keeps first capture simple. |

Pages 2–9 describe observed Figure behavior across versions. Pages 10–13 propose Flipper controls. In particular, the earlier PTT-retrigger idea conflicts with the later brief and the shipped hold-to-record interaction. Retain PTT for recording. Track-local loop banks and the arranger below are Holding Pattern proposals. [Figure research](<../Figure UI and UX Specification.pdf>) · [Holding Pattern design brief, especially pp. 2–5 and 8–12](<../Flipper One Vibes - UI and UX Design Brief.pdf>)

## What a player can do today

| Player question | Current answer | Consequence for the redesign |
| --- | --- | --- |
| Can I play while the ensemble runs? | Yes. Jam shows four tracks at a time. Left/Right picks a track, Up/Down changes hits in sixteen steps, X selects pitch on the next enabled pulse and Y changes Plaits timbre. The first soft key opens Omnichord. | Preserve those gestures. Keep the other tracks sounding while the selected instrument is under the finger. |
| Can I capture a new loop? | Yes. Hold PTT and play. A nonempty capture becomes that track’s repeating sixteen-step written phrase. It stores one attack per sixteenth, including offset and timbre at the attack. Undo last pad capture is in Edit. The musical take recorder can preserve individual strum attacks and releases. | Quick capture is already musical, but fast strums and intervening Y motion can exceed the editable phrase’s resolution. Make a captured loop recallable on its own and preserve what was heard. |
| Where is my previous riff? | A player can explicitly save a phrase in the shared 16-slot Pattern library. Scenes and chains can recall phrases. Successive PTT captures do not automatically populate a per-track loop bank. | Create a project-local history on every successful capture. Keep the existing library for named, reusable patterns across projects. |
| Can I assign Y? | Jam and Omnichord write track timbre directly. The deeper modulation system already has named macro banks, parameter bindings, curves and ranges. | Reuse the parameter registry and binding semantics. Give the four tracks independent performance assignments without consuming a shared macro bank. |
| Can I stop just this riff? | Mixer/legacy Live mute silences a channel. In the current Jam footer the labels are Omni, Views, PTT: Rec, Edit and Run/Pause. Run affects the ensemble. | Add a track loop action to the performance surface. Preserve true mute for mixing, including silencing live playing. |

A stopped Jam transport currently auditions immediately. Quantise defaults to a sixteenth and shuffle is available. Existing projects can have up to eight instruments, so keep the four-track overview paged for larger ensembles. [Current controls](OVERVIEW.md#play-from-the-front-panel) · [Panel and footer](../crates/panel/src/panel.slint) · [Pad and phrase capture](../crates/panel/src/play_pad.rs) · [Macro bindings](../crates/music/src/macros.rs)

## The first minute

Open a new **Starter jam** with kick, hats, bass and keys ready, bass selected and a useful Y assignment on every track. Keep Blank available for someone who wants silence. Restore the saved transport state when reopening a project.

1. Touch bass to hear it immediately. Press Run to hear the starter ensemble. With the clock running, holding the pad plays X on enabled pulses. Moving vertically gives an audible change even with X held still.
2. Hold PTT, play three hits and release. The display briefly reads **Bass B saved · next 1/16**. Until the boundary, the current loop remains identified. After launch the display reads **Bass B playing**. Empty capture creates nothing.
3. Tap **Stop loop**. The bass shows **Stopping · next 1/16** while the other tracks continue. When stopped, the bass pad still auditions. Tap **Start loop** to bring Bass B back at the current song position on the next sixteenth.
4. Record another pass. Open **Loops**, select Bass B and launch it again. Switch to Omnichord and strum over it. At no point does this require a filename, slot overwrite prompt or global transport restart.

## Screen and button budget

At 256 × 144, dedicate the top row to the four tracks and their sounding states. Use an outline for focus and separate glyphs for playing, stopped and queued. The selected tab can be stopped while another tab plays. Below it show the active loop name and its pending action, then the pitch/strum surface, named Y destination and rhythm strip. Keep the playhead visible while recording. Reserve the footer for the next reachable actions. Set a text priority for cramped states: **REC Bass B** and **B → A next 1/16** outrank tempo and numerical timbre. Grayscale labels must remain distinguishable in a still frame.

| Physical input | Jam | Omnichord |
| --- | --- | --- |
| Pad | X picks pitch, Y moves the named track macro. Lift releases the live part. | X crosses strings, Y moves the same track macro. Manual strumming retains the timing of each crossing. |
| D-pad | Left/Right track, Up/Down density. | Bank keeps chord selection and picking density. Explore keeps three harmonic moves plus retrace. |
| Center | Hold and swipe vertically for silent octave shifts. | Tap toggles Bank/Explore. A center-held octave swipe consumes the tap. |
| PTT | Hold to record on the track selected at press. Release to keep. | Same, including manual strums. |
| First soft key | Swap to Omnichord. | Swap to Jam. |
| View | Open **Loops** focused on this track. Its visible navigation offers Scenes, Setup and All views. Back returns to playing. | Same. Loops also allows changing the focused track without disturbing chord navigation. |
| Edit key on the performance surface | Short press **Stop loop / Start loop**. Track setup is a labeled destination in Loops. An optional long-press shortcut can wait for reach testing. | Same. The track action has identical timing in both instruments. |
| Run | Start/pause the ensemble. Preserve track launch states across pause. | Same. |

Label the contextual soft action **Stop loop** or **Start loop** on screen even though its physical legend is Edit. The center of the current footer duplicates the physical PTT as a desktop button. Keep a clickable record affordance and a visible recording indicator for pointer users. Power stays with the system. Mixer retains Mute/Solo. This arrangement gives loop launch its own physical action without stealing a chord direction, PTT, or the octave gesture. Test the Edit-label mismatch before freezing the layout.

### Two frames to prototype at native resolution

These text layouts show information priority. Brackets mark focus, a filled triangle marks a playing loop, and an arrow marks a queued change. The playing grid, loop position and contextual key labels stay in the same places during capture.

```text
JAM                         BAR 3
 Kick ▸   Hats ▸   [Bass ▸]   Keys
 Bass A → B · next 1/16       3/16
 C   D   E♭   F   G   A♭   B♭   C
 Y  Filter cutoff          820 Hz
 ● · · · | · · ● · | · · · ● | · · · ·
 Omni    Loops    REC    Stop loop   Pause
```

```text
LOOPS                       BAR 3
 Kick     A ▸
 Hats     A ▸       B
[Bass]    A ▸      [B →]       C
 Keys     A         — stopped
 Bass B queued · next 1/16
 Back    Scenes    OK: Cancel    Setup
```

If the player focuses Bass C in the second frame, A keeps sounding and B keeps its scheduled launch until another command replaces or cancels it. This makes browsing reliable even one beat before a transition. In both frames the global transport key should say **Pause** while running and **Run** while stopped.

## One expressive Y macro per instrument

**The player chooses what an upward sweep means.** Show a short musical name and value on Jam, for example **Y Echo 34%**. Track setup opens on the focused instrument with a small list of named assignments. A single destination such as Plaits Timbre, Harmonics, Morph, filter cutoff or that track’s delay send should take one selection. Let the player hear the result over the running loop. Put custom endpoints, inversion, smoothing, curve and multiple bindings under **Edit mapping**. Reuse registered units. A cutoff in Hz needs a musically useful sweep across its range.

Example starter assignments are Kick → Decay, Hats → Timbre, Bass → filter cutoff, and Keys → delay send. Audition the defaults on their actual patches before choosing them for release. Scope effects carefully: changing **Keys delay send** leaves the amount sent by the bass alone; changing shared delay feedback affects the ensemble. Keep shared targets in an explicitly labeled advanced performance mapping. When a track uses samples, offer the filter or send destinations that actually affect it.

Store the assignment with the instrument and project; sound changes should show the resulting assignment before the next touch. Capture timestamped Y movement against musical time, including vertical-only changes between attacks. Store the mapping revision with the loop so reopening an old riff after remapping the track reproduces the original expression. Offer **Use current mapping** as an explicit operation on a copy. During touch, the finger owns Y on the selected track. After lift, smoothly return to that loop’s automation at its current phase. Smooth audible parameters on the audio side and avoid a discontinuity on first contact. Preserve old timbre locks on import. Advanced Modulation remains available for editing the underlying bindings.

## Recording, phase and launch

Three settings answer different musical questions. **Note quantise** chooses when an input attack lands. **Loop length and phase** define where the recorded material sits in its cycle. **Launch quantise** chooses when an entire loop starts or stops. A launch can happen anywhere in the bar. The launch grid decides when the button takes effect. The phase rule decides which part of the loop plays at that moment.

- **Default capture.** One bar in the current meter, aligned to the transport. Capture begins on PTT press without discarding a pickup. Place events at their audible positions within the bar. If the first note was on beat three, beats one and two of that loop remain rests on every pass. While stopped, PTT arms; first pad contact or Run starts the clock and capture. With no armed capture, stopped touch simply auditions. Start with single-cycle capture and explicit longer lengths in setup; once the chosen length is filled, close the take and show **Saved** even if PTT is still down. Releasing early leaves the remaining time silent.
- **Stable copies.** Every nonempty capture allocates a new project-local loop ID. Capture stays on its original track through release or cancellation. Keep the previous loop playing until the switch boundary and suppress its notes locally while auditioning/recording that track. Other tracks never restart. A pending tap can be canceled by a second tap. A failed write leaves the old loop and its arrangement references intact. When the bank is full, offer archive/manage and retain the pending take for recovery; avoid silent eviction.
- **Launch.** In Jam, start, stop and variation switches take effect on the next swung sixteenth by default. Start joins at the song’s current phase. Derive the loop position from elapsed transport ticks since its saved cycle origin, modulo its length, so a two-bar riff rejoins in the correct bar as well as on the correct beat. Restore the Y value at that phase. Play an attack exactly on the join once and skip attacks already past. Joining during a rest or midway through a held note waits for the next onset. No extra attack is synthesized on the button press. Offer **Restart from beginning** as a separate loop action that places step one on the chosen launch boundary and establishes a new cycle origin. A stopped track remains available for live playing. On stop, release sounding notes and let effect tails decay. Mixer mute remains the way to silence the channel. Offer immediate, beat, bar and track-end launch timing in setup. Arranger scenes default to bar boundaries and can explicitly restart selected clips for a section entrance. A queued action uses the transport’s musical clock through tempo changes; pausing freezes it. Global restart returns the arrangement to its beginning and clears stale launch requests.
- **Playback fidelity.** Store positions and durations in musical ticks, including strum crossings, rests, note releases and Y movement across a loop boundary. Preserve straight versus swung offsets with one documented convention so playback applies swing once. For capture longer than one bar, stamp events against the selected length. Keep the step grid as an editable projection and make any flattening of overlapping strums explicit. The stereo recorder remains useful for exact audio, and full-performance takes still cover the whole ensemble.
- **Safe edits.** The default pass creates a variation. Put replace-in-place, overdub, interval erase, duplicate and rename in the loop editor with an explicit target and Undo. Undo of a newly captured variation restores the previous active loop. Preserve a loop that another scene references.

## Loops and the arranger

**Loops** is a performance destination, one View press from either instrument. Show four track rows and a scrolling window of their project-local versions. Each cell carries a short ID such as Bass A or Bass B. Distinguish the cursor, playing cell and queued cell. Up/Down changes row, Left/Right browses versions, OK queues the highlighted cell, and a second OK cancels its pending launch. Browsing is silent. The contextual track key stops or starts the row. Back returns to Jam or Omnichord with the same track selected. A live player can switch just the bass while a longer keys phrase keeps its place.

**Scenes** capture combinations of loop IDs and track play states. For each track a scene can say *keep current*, *stop*, or *launch this loop*. Optionally include the existing mix snapshot. **Chain** orders scenes with bar counts and a repeat setting. A minimal test song is Intro (Kick A, Bass stopped) for two bars, Groove (Kick continues, Bass A) for four, then Fill (Kick continues, Bass B) for one before cycling. Queue the set atomically at the same transport boundary. If the player launches a bass variation by hand, show **Manual override** on that row until the next scene with an explicit command for it. Keep advanced chain editing, cross-project libraries and detailed step editing under their existing named destinations; reuse the current scene and chain machinery where its timing matches.

Project-local IDs must survive a rename, reorder, restart and export. Include loops, automation mappings and references in the project bundle. Existing working phrases enter as one active loop per nonempty track; keep generator settings for generated parts and offer **Freeze to loop** for a fixed take. Preserve old projects, eight-channel ensembles, morphs and mix-only scenes. Missing imported assets should name the affected track and leave unaffected tracks playable.

## Sequence the work by what becomes playable

| Priority | Deliverable | Gate before moving on |
| --- | --- | --- |
| 1 · First-minute prototype | Native Jam shell with fixed track focus, clear audition/record/queue states, direct loop key, simple assigned Y choices. Starter jam and Blank both accessible. | A new player records bass over kick, stops just bass and brings it back without opening settings or receiving coaching. Record hesitations and fix the most frequent one. |
| 2 · Capture and loop bank | Non-destructive track-local versions, phase-preserving launch, accurate expression, Undo, persistence, bank-full recovery. Loops page works with physical key equivalents. | Record A then B, recall A after restart, export/import the project, and compare note edges and automated parameter values with the original. A and B remain independently playable. |
| 3 · Arrange on stage | Scene combinations, bar counts, cycling and manual override, including mixed loop lengths. | Run the Intro/Groove/Fill example twice. Verify no kick restart at bass swaps, no duplicate attack on the boundary, and valid references after renaming Bass B. |
| 4 · Configurable depth and polish | Multi-target macro editing, motion-only overdub, longer captures, alternate launch timing, legacy route parity and grayscale legibility. | Make a two-target bass sweep, record it, remap Y, and recall the old take. The old sweep sounds as recorded. All deeper V1 editing and recovery routes remain reachable. |

Prototype loop start/stop on an existing phrase for priority 1. Promote it to the versioned storage model in priority 2. Keep recording and launch commands on a bounded audio-clock queue. Prepare and save loops off the audio thread; publish complete versions at boundaries. This avoids disk work or partial state swaps inside a callback. Keep groove-file interchange and new synthesis models outside the critical path for this overhaul.

## Validate musical decisions without hardware

Use **`just dev`** on this workstation for the first-riff trial. It runs the native desktop instrument with an enlarged panel and the same Rust engine, controls and timing. Use **`just sim`** to review the 256 × 144 layout at native size. Give the desktop pad mouse drag, PTT on A, arrows for the D-pad and Enter for center. QEMU has a separate job: install the ARM64 package, confirm the guest input/lifecycle path and check stereo routing, then shut the guest down. The playtest profile requests 2 GiB and four virtual CPUs. On this x86 host QEMU translates ARM instructions in software. Ninety-six GiB of host RAM does not establish the bottleneck. CPU translation, scheduling contention and audio forwarding are plausible contributors; host memory pressure requires measurement. Native musical feel is still a workstation result. [Simulator and native launch instructions](Development.md#interactive-simulator) · [Recorded native and ARM64 results](Verification.md#four-track-jam)

**Proposed acceptance tests**

1. Give three first-time players one task and no control map: record a bass variation over a kick, stop bass, then bring back the first riff. Target a first sound within five seconds and a saved loop within one minute. Log unintended global stops, lost takes, mistaken track focus and requests for help. Test with the sound on.
2. At 120 BPM in straight 4/4, start a one-bar bass loop just before beat 3. Its beat-3 attack must sound once on beat 3; its beat-1 attack must wait until the next bar. Stop on beat 4 and rejoin in a rest. Check that no extra note attacks on re-entry. Repeat with a two-bar loop and verify the correct half plays. Separately select Restart from beginning and verify step one sounds on the chosen boundary. Verify the kick is continuous. Repeat with shuffle, note quantise Off, tempo changes, unequal loop lengths, stop cancellation and external clock.
3. Hold X still on one bass note. Move Y from low to high between two hits. Listen back for the intervening sweep and inspect its trajectory. Repeat with keys delay send and ensure the bass send and master feedback stay fixed. Change patches, reload and exercise Undo.
4. Record, cancel, fill the bank and simulate an interrupted save on a disposable project. The last committed loop and scene remain recoverable. Load old projects, including Blank, Detroit, the older-format fixture and the 128-step phrase. Verify that untouched projects render as before.
5. Inspect a native-resolution screenshot during a queued stop and during recording. Ask which track will change, what will happen and when. On hardware later, test center-plus-swipe reach, accidental PTT release, headphone latency, sustained polyphony and thermal behavior.

## Implementation handoff

Jam and Omnichord now lead directly to the project’s loop shelf. The local build implements per-track stop/start, song-phase joins, an explicit captured-loop restart, five launch grids, nondestructive PTT variations, longer takes, a Y-only pass, scene capture and cycling. Track setup provides seven Y destinations, an optional second binding, reversible endpoints and three response curves. The [play guide](OVERVIEW.md#play-from-the-front-panel) describes the shipped buttons and the [verification record](Verification.md#performance-loop-workflow) identifies the checks run.

The first-player trial and physical reach and latency checks still require people and hardware. Loop IDs are letters. Custom loop names, arbitrary bank reordering, interval erase and clip-specific scene restarts remain design ideas. The explicit restart action currently applies to captures with recorded note edges. A full bank must free its last unused slot before recording. Review these limits and the Edit-key label mismatch during the first-player trial.
