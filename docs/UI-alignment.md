# From the V1 panel to a playable Pattern view

**Design review proposal · December 17, 2026.** A fresh session exposes All controls. The saved and factory projects in the comparison below open on Live. A player can edit a written phrase while the ensemble plays and recover the project after restart. The proposed Pattern surface would also let the player start, release and retrigger a selected phrase by touch while the song clock runs independently.

The inventory below covers the eight-view V1 candidate, ARM64 AppImage `2e2d15cef1aa`, exercised on Flipper OS 2517. The instrument count is configurable from one to eight. Live, Instrument, Sequence, Modulation, Mixer, Scenes and Project / settings group controls by task. All controls provides the full list. The comparison below shows the same four saved fixtures on desktop and guest. The beat indicator advances during capture. Both targets show the restored channel count, tempo, mute state and macro assignments. [Panel routes](../crates/panel/src/views.rs) · [Build and recovery evidence](Verification.md#persistent-interactive-simulator)

![Baseline views for Blank, Detroit Techno, a version 1 project and a 128-step phrase on desktop and Flipper OS](ui-fixtures/panel-baseline.png)

**Playable build.** Jam and Omnichord are the first two destinations. The original Scale play concept has become an ensemble Jam view with four track tabs, a Euclidean rhythm strip and per-track capture of note edges and assignable Y expression. Edit stops or starts the selected loop. View opens the loop bank, track setup and loop scenes. Hold the D-pad center and swipe vertically to shift octave in either instrument. The first soft key swaps between them, and OK switches Omnichord between Bank and Explore. The diagrams below are the design references. [Implemented controls and capture resolution](OVERVIEW.md#play-from-the-front-panel)

## Performance controls

The concept puts the phrase under the left thumb and track selection and rhythm under the right. A player can move between instruments, change the rhythm and play a variation without leaving the performance surface.

![Performance concept showing the touchpad, directional controls and hold-to-record button](concept/performance.png)

| Physical input | Proposed behavior |
| --- | --- |
| Touch the pad | Fresh contact triggers the selected instrument. Hold to play its rhythm, lift to release, and touch again to retrigger. |
| Slide left or right on the pad | Move through quantised pitches in the track’s active pitch set. A player could sweep through a triad or pentatonic scale in one motion. |
| Slide up or down on the pad | Shape the sound of the held phrase. The sketch labels this axis **Filter/FX wet**. An assignable Y macro could also target a Plaits parameter or an effect. Show the active mapping so the player knows what a slide will change. |
| D-pad left or right | Select the previous or next instrument. Show the newly selected track and release any live gate on the track being left. |
| D-pad up or down | Adjust the selected instrument’s rhythm. The sketch offers **rhythm complexity** or **Euclid division**. The prototype needs to name the quantity it changes: for example, five hits in sixteen steps has a different effect from changing the clock division. |
| Hold the top button (PTT) | Record the performance into a loop for the selected track. The design brief proposes locking the target on press. Check release behavior and loop boundaries in the capture prototype. |

The hardware sketch establishes the hand movements. The 256 × 144 screen layout, the default Y assignment and the precise rhythm control are still design choices. Exact note entry, parameter editing and project recovery remain available through the existing MVP routes.

## What to carry forward

Figure gives a player a consistent instrument identity across Pattern and Tweaks. Holding the playing surface gives a rhythm a beginning and an end. Editing during playback, scale assistance and choosing when to record all have counterparts in Holding Pattern. The engine already keeps the kick in time during bass edits, quantizes generated pitches, and lets the performer record the stereo master explicitly. The panel can record XY modulation gestures, timestamped musical takes and stereo WAVs. The proposed Pattern interaction still needs an independently triggered phrase with touch release and latch behavior. [Performance takes](Verification.md#timestamped-performance-takes) [Figure research, pp. 3–9](<../Figure UI and UX Specification.pdf>) · [Design brief, pp. 2–6, 10](<../Flipper One Vibes - UI and UX Design Brief.pdf>)

| Player intent | Working V1 route | Proposed destination and parity check |
| --- | --- | --- |
| Play and shape a track | Voice cycles through the ensemble’s active channels. Model, pitch, harmonics, timbre, morph, FM, decay, LPG, aux mix and polyphony have individual rows. Named presets can be saved and recalled. | Pattern shows the selected channel, note and one named expression control. Edit opens the full Plaits settings. Recall a factory patch and compare model identity, parameter values and rendered audio. Keep all 24 model choices. |
| Set rhythm or write exact notes | Sequence selects the current instrument’s written steps, range tools, generator, rate, capture and pattern slots. The eight instruments support 128-step phrases, probability, accents, ratchets, timing offsets, durations and eight Plaits locks. | In Pattern, D-pad Up/Down changes the displayed rhythm setting and Left/Right selects the instrument. Edit opens the original step editor at the selected step. Change hits from four to five over 16 slots and count five attacks across the same bar. Separately change clock division when supported. Save and reopen a 128-step phrase with a rest, zero-valued lock and triple trigger. |
| Explore pitch and timing | Shared and local scales, custom pitch classes, octave limits and voice leading coexist with chromatic written notes. Swing, time signature, tap tempo and restart use the performance list. | Global owns shared timing and tonality. Track Edit owns register and local overrides. Transpose the playable starter degrees from C to D major. Compare the untouched written phrase, percussion events and stored custom scale. |
| Shape sound while playing | Modulation edits both named multi-target macro banks, per-destination ranges and curves, and clocked two-axis gestures. Live exposes both macro values. | Pattern pairs quantised X pitch with the named Y sound control. Tweaks exposes its assignment and exact value. Keep exact single-step adjustments. Touching Tweaks must preserve note phase. Recording and replaying a sweep needs timestamped control events. |
| Mix and arrange | Gain, pan, mute, solo, effects sends and master are available. Mixer provides channel and stereo level metering. Four mixer scene slots can recall on musical boundaries. | Mix opens on the selected channel. Keep Scenes as a named destination. Recall Detroit’s breakdown while editing bass and verify the same mixer values and boundary. |
| Save, recover and export | The panel supports autosave recovery, named instrument and pattern slots, six factory ensembles, project bundles with samples, musical takes and stereo master export. | Library distinguishes loading a song, saving a copy and exporting audio. Preserve CLI import/export and the separate master recorder. Round-trip a copy with its seed, mixer scenes, patch identity and macro mappings. Force a save failure on a disposable copy, retry and verify its edited state. |

Use the Rust Plaits port for synthesis and FunDSP for the existing filters and shared effects. The existing Enigma-derived generator and Euclidean controls can supply the first Pattern prototype. The Figure wheels are interaction references. The current generator inventory also includes Brownian and weighted pitch. Preserve their tested seeded behavior when exposing them through new controls. [Upstream inventory](Upstreams.md) · [Design brief, p. 7](<../Flipper One Vibes - UI and UX Design Brief.pdf>)

## Control conflicts that need a decision

- **PTT and touch.** Figure’s proposed device map uses PTT for retriggering. The later design brief assigns retrigger to fresh pad contact and PTT hold to capture. Use the later mapping for the prototype. Establish that the Linux path reports press, release, focus loss and touch coordinates. Test a button-play route if raw touch is unavailable. Hardware reach and accidental pitch movement while pressing PTT need a device trial. [Figure, pp. 10–13](<../Figure UI and UX Specification.pdf>) · [Design brief, pp. 3–5](<../Flipper One Vibes - UI and UX Design Brief.pdf>)
- **Five footer keys.** The current performance footer assigns transport, next voice, mute, mutate and freeze to ESC, View, Power, Edit and Run. The brief reserves Power for the system, uses View for navigation and Run for transport. Prototype those assignments only inside the proposed playing surface. Give mute a single visible action on Mix and preserve mutate and freeze in track actions. Compare old and new action counts before retiring any route.
- **Startup and focus.** Blank currently opens a silent written phrase. Loading restores saved transport settings. Offer the proposed audible starter as an explicit new-song choice. Verify returning-project play state, autosave precedence, exact editor return position and release of any live gate on focus loss.

## December 17 candidate review

Keep the current controls through base MVP acceptance. On all four fixtures, Live gives immediate access to transport, voice selection and mute. A single OK opens the bass editor on these ensembles. A single Back opens the view chooser. Reassigning the D-pad globally would change both tempo editing on Live and step navigation in Sequence. Scope the proposed mappings to a future Pattern view and keep an exit back to Live. [Current button map](OVERVIEW.md#run-on-ubuntu-2404)

The next prototype should answer two questions on hardware. Can a player retrigger a note reliably by lifting and touching the pad while the kick stays on time? Can they press and release PTT to capture a phrase without accidentally changing pitch? These decisions affect the proposed control map. The existing stereo and project fixtures provide the regression baseline for any subsequent change. [Fixture results](Verification.md#ui-baseline-for-four-saved-projects)

## Proposed sprint for review

| Order | Deliverable | Exit test |
| --- | --- | --- |
| 1 | Freeze baseline fixtures and key mappings on the V1 candidate. Include Blank, Detroit, a legacy project and a 128-step phrase. Capture native and guest screens and deterministic WAVs. | Every route above has an old-path result, including ranges, shortcut cost and what persisted. Document any untested capability. |
| 2 | Prototype Bass Pattern on the existing Slint panel. Show the selected instrument, quantised pitch, Y destination and rhythm setting. Distinguish transport from Ready/Held/Latched. Implement the button route alongside simulated pad start, move and end. | From stopped, touch to sound low C, slide X through in-key pitches, and sweep Y while holding X steady. Verify that Y changes the named sound control while the pitch holds. Release, latch and restart without opening a menu. Use the D-pad to select a second instrument and adjust its rhythm. Switching track or losing focus releases input. A 1× capture shows the focused track and the next action. |
| 3 | Add timestamped live phrase starts, release and pitch changes to the audio path. Keep these events ordered independently of parameter snapshots. | At 120 BPM, kick onsets stay at 0, 500, 1000 and 1500 ms. With Touch quantise Off, bass starts at 60 and 735 ms yield attacks at 60, 560, 735 and 1235 ms. Check the canceled 1060 ms repeat, one attack on a coincident press, and latency versus the negotiated callback interval. |
| 4 | Run the first-riff trial and legacy project comparisons on native and guest builds. Log hesitations, timing and parity failures. | Reopen and render each unedited fixture. For an edited copy, only the intended musical state changes. Record physical touch, one-handed play and headphone timing separately when hardware is available. |

**Following sprint candidates.** Add target-locked PTT capture, cancellation and interval erase across loop wrap, then Tweaks motion capture, contextual page navigation and library recovery feedback. Compare saved and replayed off-beat offsets and restore the last completed edit on the selected target. These features depend on ordered live input and an editable take representation.

The current evidence covers the existing paths. The proposed routes, performance timing examples and new-player trial are acceptance tests awaiting implementation and review. [Design brief, pp. 10–12](<../Flipper One Vibes - UI and UX Design Brief.pdf>)

## Post-MVP ideas for discussion

### Two ways to play one instrument

**Illustrated control maps** · [Scale play](concept/scale-play.png) · [Omnichord manual strum](concept/omnichord-manual.png) · [Omnichord clocked picking](concept/omnichord-clocked.png)

Give each instrument a choice of **Scale** or **Chord strum** in a proposed Play view. Keep the same Plaits patch or sample when switching. The song supplies the root, and the instrument’s pitch set determines what lies across X. A bass in D minor pentatonic offers D–F–G–A–C. A strummer on D minor offers D–F–A across successive octaves. Chord selection belongs to the strummer by default so changing it during a solo leaves the bass and the song progression alone.

| Input in Play | Scale | Chord strum |
| --- | --- | --- |
| Pad contact and X | Touch queues the pitch under the finger on the selected timing grid. Sliding selects another scale degree. Hold to repeat the current pitch when rhythm is enabled. | Touch plucks the first string. Crossing another string plucks it once, in either direction. Holding still lets it ring. A chord change under a stationary finger takes effect on the next pluck. |
| Y | Shape one named destination, initially timbre for Plaits. | Same mapping. Moving vertically on one string changes its color without plucking it again. |
| D-pad Left / Right | Previous / next instrument, as in the concept. | Previous / next chord in the instrument’s bank. Put the chord name and its two neighbors on screen. |
| D-pad Up / Down | Add / remove one Euclidean hit per cycle on the played instrument. Show the actual count, e.g. **5/16**. | Adjust the same count for an optional clocked picking rhythm. Start in **Manual**, where swipe speed supplies the rhythm. Up from Manual enables one hit; Down from one returns to Manual. |
| PTT | Hold to capture into the selected instrument’s phrase. Lock the target on press. Release to end the take and offer Undo. | Same. Capture the sounding pitches, timing and expression so a later chord change preserves the take. |
| View / Edit / Back / Run | View opens track and page selection, Edit opens the selected instrument’s pitch set, register, Y assignment and rhythm settings, Back returns to the previous context, and Run controls transport. | Same. View supplies track selection while Left / Right is occupied by chords. Edit also sets the chord bank and voicing. |

Keep Power available to the system. Show the D-pad assignment on Play, e.g. **← Dm → · ↑↓ Manual**, and keep the instrument name visible. In menus, the D-pad navigates and OK selects. A player should be able to change chord, adjust density and capture a sweep without holding a modifier. Existing button-to-modulation mappings need an explicit input-ownership rule so one press cannot silently perform two musical edits.

**What the app already supplies.** Tonal context supports project and instrument settings, major, minor, minor pentatonic, modes and custom pitch classes. The sequencer supplies hit count, rotation and track rate independently. The panel has assignable macros, XY gesture recording and editable cycle capture. The live note path and voice-stealing policies can be exercised before deciding how many ringing strings the device can sustain. [Harmony](../crates/music/src/harmony.rs) · [Current controls and recording](OVERVIEW.md)

**What this adds.** The touch reader currently sends changed XY values and clears its own state on lift. Play needs ordered contact, movement and release, including release on focus loss. Fast swipes must emit intervening strings in order. Boundary jitter needs a small dead band. Chord banks, per-instrument voicings and mapping a chord or scale across the pad are new performance controls. One or two Plaits voices per instrument will cut older tails on a sustained triad. Test a two-voice pluck first and measure the cost before promising a ringing chord. PTT needs press/release delivery to the app and an editable take writer that handles loop wrap. [Current pad reader](../crates/panel/src/touchpad.rs) · [Input and voice behavior](OVERVIEW.md)

**First simulator trial.** Keep a kick looping and select a strummer. Swipe across C–E–G, reverse, then move vertically over G. Listen for three ascending attacks, the crossed strings on return, and no attack from Y alone. Change to F while holding still, then cross one string. Enable four hits over sixteen steps and raise it to five over the next cycle. Verify five pulses, the same cycle length and unchanged kick onsets. Hold PTT over a bar line, release, change chord, and replay the captured pitches. Check the saved kick and written phrase after Undo. Physical button reach, pad feel and PTT reliability remain for the device trial.

### Keybed timing and groove files

In the proposed Tempo settings, put **Touch quantise** beside **Shuffle**. Save both with the project. Touch quantise defaults to **1/16** for the Scale keybed. Offer Off, 1/32, 1/16, 1/16 triplet, 1/8 and 1/4. With transport running, the next eligible grid line triggers the note. With Off, the audio engine plays it as soon as it receives the touch. X still picks notes from the chosen pitch set and Y expression stays continuous. With transport stopped, allow immediate audition. Keep manual Omnichord strums free by default so two crossed strings retain the time between them.

Use the existing 50–75% Swing value for Shuffle. At 120 BPM, a touch 80 ms after the beat sounds at 125 ms on a straight sixteenth grid, or at 150 ms with 60% shuffle. The next eighth-note boundary is 250 ms in both cases. Show the selected note immediately on contact. Preserve a short tap as one queued pluck even if the player lifts before its onset. Leaving the instrument cancels pending input. PTT capture records the heard timing and replay applies the groove only once. Test the straight, shuffled and Off cases against the same running kick. [Existing transport behavior](OVERVIEW.md)

**Groove interchange proposal.** Start with Standard MIDI File import/export using a one- or two-bar reference clip with one note per grid step. Note starts carry timing and velocities carry accents. A versioned, editable JSON representation can keep the grid, loop length, signed offsets in musical ticks, ticks per quarter and step velocities explicit. Store the selected template with the project. A timing amount blends from straight to the template; use simple Shuffle or a template as the timing source to avoid doubling a swung offbeat.

Live uses `.agr` grooves. Dragging one from its Groove Pool onto a MIDI track creates an editable clip that can be exported as MIDI. In the other direction, bring a reference MIDI clip into Live and use **Extract Groove**. This exchanges the played timing and accents. Live’s randomization and Groove Pool settings would need separate handling for direct `.agr` compatibility. Validate with a user-authored swung clip and an accented clip before promising a direct reader. [Ableton Live groove manual](https://www.ableton.com/en/manual/using-grooves/) · [Standard MIDI Files](https://midi.org/standard-midi-files)

### Explore chords on the D-pad

In Omnichord, offer **Bank** and **Explore** as chord navigation choices. In Explore, put the current triad in the center of the display and label the directions with the actual destination chords. A major or minor triad forms a triangle on the Tonnetz. Each of its three edges leads to a chord sharing two of its three notes. That gives the player three harmonic moves and leaves a fourth direction for retracing the path. [Tonnetz diagrams and chord relationships](https://en.wikipedia.org/wiki/Tonnetz)

| Direction | Move | From C major |
| --- | --- | --- |
| ← | Parallel major/minor, changing the third | C minor, keeping C and G |
| ↑ | Relative major/minor | A minor, keeping C and E |
| → | Exchange the root of a major triad or the fifth of a minor triad by a semitone (Leittonwechsel) | E minor, keeping E and G |
| ↓ | Retrace the last chord change, one press per step | Available after the first move |

Try **C → Am → F → Fm** with **↑ → ←**, strumming once after each press. On the last move only A falls to A♭. Allow that departure from C major and keep the change local to the strumming instrument. A direction press prepares the chord for the next pluck. XY still handles strumming and expression, and PTT still captures the phrase. Center OK toggles the D-pad between Explore and the existing Bank controls so Up/Down can adjust picking density without losing the current chord. Back keeps its page-navigation role. This is a proposed control map for the simulator.
