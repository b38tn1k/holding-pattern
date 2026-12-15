# From the V1 panel to a playable Pattern view

**Design review proposal · Updated December 11, 2026.** A player can already write a bass line over a running kick, change its Plaits model and recover the song after restart. The largest gap appears before the first edit. A saved or factory ensemble opens on Live, where OK takes the player into note editing. The design opens on a bass instrument the player can sound, release and retrigger by touch while the song clock runs independently.

The comparison uses the four-track Holding Pattern ARM64 AppImage with live mixer meters, tested in Flipper OS 2517, and its 256 × 144 native desktop panel. The AppImage SHA-256 starts with `6770d5c6128e`. Factory Detroit Techno uses version 2 JSON. Recheck the inventory against the eventual V1 release before changing defaults. [Current controls](OVERVIEW.md#run-on-ubuntu-2404) · [Build evidence](Verification.md#live-mixer-meters) · [Factory fixture](../factory/detroit-techno.json)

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

Figure gives a player a consistent instrument identity across Pattern and Tweaks. Holding the playing surface gives a rhythm a beginning and an end. Editing during playback, scale assistance and choosing when to record all have counterparts in Holding Pattern. The engine already keeps the kick in time during bass edits, quantizes generated pitches, and lets the performer record the stereo master explicitly. The missing interaction is an independently timed live phrase with a gate, latch and editable performance take. A stereo WAV can preserve what was heard, but cannot reopen an individual gesture for editing. [Figure research, pp. 3–9](<../Figure UI and UX Specification.pdf>) · [Design brief, pp. 2–6, 10](<../Flipper One Vibes - UI and UX Design Brief.pdf>)

| Player intent | Working V1 route | Proposed destination and parity check |
| --- | --- | --- |
| Play and shape a track | Voice cycles through the ensemble’s active channels. Model, pitch, harmonics, timbre, morph, FM, decay, LPG, aux mix and polyphony have individual rows. Named presets can be saved and recalled. | Pattern shows the selected channel, note and one named expression control. Edit opens the full Plaits settings. Recall a factory patch and compare model identity, parameter values and rendered audio. Keep all 24 model choices. |
| Set rhythm or write exact notes | Generated hits, rotation, length and phase offset shape generated tracks. OK opens bass entry. Bass steps exposes accents, chance, ratchets and three parameter locks. Tools provides undo, redo, revert and commit. | In Pattern, D-pad Up/Down changes the displayed rhythm setting and Left/Right selects the instrument. Edit opens the original step editor at the selected step. Change hits from four to five over 16 slots and count five attacks across the same bar. Separately change clock division when supported. Save and reopen a 128-step phrase with a rest, zero-valued lock and triple trigger. |
| Explore pitch and timing | Shared and local scales, custom pitch classes, octave limits and voice leading coexist with chromatic written notes. Swing, time signature, tap tempo and restart use the performance list. | Global owns shared timing and tonality. Track Edit owns register and local overrides. Transpose the playable starter degrees from C to D major. Compare the untouched written phrase, percussion events and stored custom scale. |
| Shape sound while playing | Macro A and B each address one registered target. Assignments, live filters and shared effects are usable during playback. | Pattern pairs quantised X pitch with the named Y sound control. Tweaks exposes its assignment and exact value. Keep exact single-step adjustments. Touching Tweaks must preserve note phase. Recording and replaying a sweep needs timestamped control events. |
| Mix and arrange | Gain, pan, mute, solo, effects sends and master are available. Meters show four channel peaks and stereo output. Four mixer scene slots can recall on musical boundaries. | Mix opens on the selected channel. Keep Scenes as a named destination. Recall Detroit’s breakdown while editing bass and verify the same mixer values and boundary. |
| Save, recover and export | Bass editor Save, autosave recovery, 16 library slots, six factory ensembles, preset and project JSON exchange, and stereo WAV recording already work. | Library distinguishes loading a song, saving a copy and exporting audio. Preserve CLI import/export and the separate master recorder. Round-trip a copy with its seed, mixer scenes, patch identity and macro mappings. Force a save failure on a disposable copy, retry and verify its edited state. |

Use the Rust Plaits port for synthesis and FunDSP for the existing filters and shared effects. The existing Enigma-derived generator and Euclidean controls can supply the first Pattern prototype. The Figure wheels are interaction references. New O&C algorithms named in the design, such as Sequins Brownian direction, need separate implementation and attribution evidence before appearing in a menu. [Upstream inventory](Upstreams.md) · [Design brief, p. 7](<../Flipper One Vibes - UI and UX Design Brief.pdf>)

## Control conflicts that need a decision

- **PTT and touch.** Figure’s proposed device map uses PTT for retriggering. The later design brief assigns retrigger to fresh pad contact and PTT hold to capture. Use the later mapping for the prototype. Establish that the Linux path reports press, release, focus loss and touch coordinates. Test a button-play route if raw touch is unavailable. Hardware reach and accidental pitch movement while pressing PTT need a device trial. [Figure, pp. 10–13](<../Figure UI and UX Specification.pdf>) · [Design brief, pp. 3–5](<../Flipper One Vibes - UI and UX Design Brief.pdf>)
- **Five footer keys.** The current performance footer assigns transport, next voice, mute, mutate and freeze to ESC, View, Power, Edit and Run. The brief reserves Power for the system, uses View for navigation and Run for transport. Prototype those assignments only inside the proposed playing surface. Give mute a single visible action on Mix and preserve mutate and freeze in track actions. Compare old and new action counts before retiring any route.
- **Startup and focus.** Blank currently opens a silent written phrase. Loading restores saved transport settings. Offer the proposed audible starter as an explicit new-song choice. Verify returning-project play state, autosave precedence, exact editor return position and release of any live gate on focus loss.

## Proposed sprint for review

| Order | Deliverable | Exit test |
| --- | --- | --- |
| 1 | Freeze baseline fixtures and key mappings on the V1 candidate. Include Blank, Detroit, a legacy project and a 128-step phrase. Capture native and guest screens and deterministic WAVs. | Every route above has an old-path result, including ranges, shortcut cost and what persisted. Document any untested capability. |
| 2 | Prototype Bass Pattern on the existing Slint panel. Show the selected instrument, quantised pitch, Y destination and rhythm setting. Distinguish transport from Ready/Held/Latched. Implement the button route alongside simulated pad start, move and end. | From stopped, touch to sound low C, slide X through in-key pitches, and sweep Y while holding X steady. Verify that Y changes the named sound control while the pitch holds. Release, latch and restart without opening a menu. Use the D-pad to select a second instrument and adjust its rhythm. Switching track or losing focus releases input. A 1× capture shows the focused track and the next action. |
| 3 | Add timestamped live phrase starts, release and pitch changes to the audio path. Keep these events ordered independently of parameter snapshots. | At 120 BPM, kick onsets stay at 0, 500, 1000 and 1500 ms. Bass starts at 60 and 735 ms yield attacks at 60, 560, 735 and 1235 ms. Check the canceled 1060 ms repeat, one attack on a coincident press, and latency versus the negotiated callback interval. |
| 4 | Run the first-riff trial and legacy project comparisons on native and guest builds. Log hesitations, timing and parity failures. | Reopen and render each unedited fixture. For an edited copy, only the intended musical state changes. Record physical touch, one-handed play and headphone timing separately when hardware is available. |

**Following sprint candidates.** Add target-locked PTT capture, cancellation and interval erase across loop wrap, then Tweaks motion capture, contextual page navigation and library recovery feedback. Compare saved and replayed off-beat offsets and restore the last completed edit on the selected target. These features depend on ordered live input and an editable take representation.

The current evidence covers the existing paths. The proposed routes, performance timing examples and new-player trial are acceptance tests awaiting implementation and review. [Design brief, pp. 10–12](<../Flipper One Vibes - UI and UX Design Brief.pdf>)

## Post-MVP ideas for discussion

**OMNICHORD Mode** — After the MVP is complete, explore choosing a chord with the panel buttons and strumming its notes across the touchpad while the ensemble plays.
