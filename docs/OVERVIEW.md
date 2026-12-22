# Holding Pattern

Holding Pattern is a standalone generative music prototype for the Flipper One. Projects open with kick, hi-hat, bass and strings and can use one to eight independent instrument channels. Each channel drives one or two Plaits voices. The 256 × 144 Slint panel uses the same musical engine as the WAV renderer and ARM64 build.

Existing installations continue to use the `pulse-garden` data directory, `PULSE_GARDEN_*` settings and `/pulse-garden/` OSC addresses so saved ensembles and controller mappings carry forward. Design PDFs and generated verification captures referenced in the contributor notes live in the development workspace.

## Play from the front panel

Holding Pattern starts on **Jam** with bass selected where available. Jam shows four track names at a time, the selected scale, a keyboard and a sixteen-step rhythm strip. The outline marks the loop position. Hold the device pad (or drag over the desktop keys) and the selected instrument plays the pitch under your finger on each enabled pulse. Its sequenced part resumes when you lift. The other tracks keep playing. The first soft key switches straight between Jam and **Omnichord**. View opens **Loops** for the selected track. Back from Jam or Omnichord opens the full view chooser. The original sequencer, mixer and library remain accessible below them. A saved in-progress pattern morph resumes in Sequence.

| Control | Jam | Omnichord |
| --- | --- | --- |
| Pad X / Y | Choose the next pulse’s pitch / sweep the track’s Y assignment | Pluck crossed chord strings / sweep the same assignment |
| Left / Right | Previous / next instrument | Previous / next chord in Bank |
| Up / Down | More / fewer pulses in a sixteen-step cycle | In Bank, increase from Manual for clocked picking and decrease to return |
| Hold OK and swipe up / down | Shift the selected track one octave per swipe threshold. Lift to resume playing. | Same, with the octave shared between modes. |
| Tap OK | — | Switch Bank and Explore. In Explore, Left flips major/minor, Up selects the relative, Right exchanges the leading tone, Down retraces. Tap the direction legend for the same switch on desktop. |
| PTT (A on desktop) | Hold while playing to capture a phrase | Same. A chord change is silent until a new pluck or clocked attack. |
| Edit / Run | Stop or start this track’s loop / pause or run the ensemble | Same |

**Record a second bass line.** Press Run, select Bass with Left/Right and choose three hits with Up/Down. Hold PTT while you play the pad. Release to keep the riff. Bass A retains the first part and Bass B contains the new take. Playing into the third beat leaves the preceding beats empty. When the transport is stopped, PTT arms capture and the first touch or Run starts the clock. A plain touch while stopped auditions the instrument.

**Bring the old riff back.** Edit stops or starts the selected loop. The clock and the kick carry on, and the stopped track still responds to your fingers. Start joins at the current song position on the next swung sixteenth. To change variations, press View for **Loops**, use Up/Down to pick the track, Left/Right to browse, and OK to launch. Press OK again on a pending variation to cancel it. Back returns to the instrument. The bracketed letter shows what you are browsing. The triangle and arrow identify the playing and requested slots.

**Assign Y.** From Loops press Edit for **Track setup**. It opens on the focused track’s Y assignment. Left/Right selects Timbre, Harmonics, Morph, Decay, low-pass cutoff, echo send or reverb send. Up/Down reaches a second destination, bottom and top endpoints, and the response curve. Reverse the endpoints for an inverted sweep. New starter tracks use kick decay, hats timbre, bass cutoff and strings echo send. Older projects retain their timbre mapping. Each take stores its destinations and the resulting Y movement, including movement between attacks. To make a variation with the same notes, select **Capture → Y motion only**, return to the instrument and record a vertical sweep with PTT.

**Time and capacity.** Setup includes note quantise (default 1/16, with Off), shuffle, scale, root and tempo. Launch has its own timing choice of immediate, sixteenth, beat, bar or track end. **Restart captured loop** puts the beginning of a captured riff on the launch boundary. A normal Start keeps the song phase. Choose one, two, four or eight bars at the current meter, up to 128 sixteenths. Each track has 16 slots, A–P. Empty and over-capacity takes leave the previous loop playable. To release a slot, select an earlier loop and choose **Discard last unused slot** in setup. Confirm with OK. The active loop and loops used in scenes are protected. **Undo last pad capture** returns to the preceding part.

**Cycle an arrangement.** From Loops choose Scenes. Up/Down selects one of four scenes. PTT saves the current combination of loops and stopped tracks. Saving over a scene takes a second press. A track set to **Keep current** in setup continues through that scene. Left/Right changes the section’s bar count. OK launches the selected scene on the next bar while playing. **Cycle** runs the chain and **End cycle** returns to manual launches. The existing Scenes editor handles detailed chain order and follow actions. Loop banks and scenes travel with the saved project.

The sequencer exposes a sixteenth-note projection of a capture. A written-note edit switches that working phrase to step playback. The raw capture preserves up to 128 note edges, including quick strums and releases, and 96 Y positions. The ensemble take and stereo recording routes remain available in Live and Mixer.

## UI navigation map

![Eight sequencing, mixing and project panel views](ui-navigation/Views.png)

The earlier navigation map includes linked views and 326 panel and browser captures from before the rename. [Open the archived SVG map](ui-navigation/Pulse-Garden-UI.svg) · [Browse archived screenshots](ui-navigation/screenshots) · [Download the ZIP](ui-navigation/Screenshots.zip)

## Build and verify a release

Run `just release` to build the ARM64 AppImage and matching source archive and verify their packaged content and notices. To check an existing pair in `out/`, run `just verify-release` from the matching source checkout. [Build prerequisites and offline instructions](Development.md#build-the-source-and-binary-release)

## Run on Ubuntu 24.04

Install host prerequisites once using the Ubuntu package manager. With [rustup](https://rustup.rs/) available, the repository selects Rust 1.92.0 and installs its declared target and components when Cargo first runs. The workspace-local setup from this development session is detected automatically.

```sh
sudo apt install build-essential git curl python3 pkg-config libasound2-dev \
  libxkbcommon0 libxkbcommon-x11-0 libwayland-client0 libfontconfig1 fonts-dejavu-core
scripts/cargo-local fetch --locked
scripts/check
scripts/run-desktop
```

`scripts/run-desktop 1` uses the 1× panel scale. The default 3× scale enlarges the same 256 × 144 UI for a desktop. Use the system's default 48 kHz stereo output. The panel reports when opening audio fails. Once the dependencies are fetched, the build, WAV renderer, and desktop app can run offline.

In the simulator, use the D-pad on the device frame. On the desktop, use the arrow keys.

| Panel control | Desktop key | Action |
| --- | --- | --- |
| D-pad up or down | ↑ / ↓ | Choose a parameter |
| D-pad left or right | ← / → | Adjust the selected parameter |
| First soft key | Space / Z | Pause or resume |
| OK | Enter | Open the bass editor or activate the selected project or scene action |
| Second soft key | X | Select the next voice |
| Third soft key | C | Mute or unmute the selected voice |
| Fourth soft key | V | Mutate the selected pattern |
| Fifth soft key | B | Freeze or unfreeze the selected pattern |
| Back | Backspace | Open Views from a named view. In All controls, return to Tempo or background the app from Tempo |

Loading a project from the library opens **Live**. Each numbered channel has a peak meter. The highlighted number identifies the selected instrument and **m** marks a muted one. Below the meters are the last recalled scene, any queued transition, and the two macro assignments and values. From the overview, Left/Right changes tempo, Down selects Macro A, and OK opens the bass editor. In a one- or two-channel ensemble, OK edits the selected instrument. Back opens Views.

In **All controls**, from **Tempo**, press **Down** to **Tap tempo**, then **Right** to open **Views**. You can also click the heading with the down arrow. Use the D-pad to highlight Jam, Omnichord, Live, Instrument, Sequence, Modulation, Mixer, Scenes, Project/settings or All controls, then press **OK**. Up/Down browses controls within the selected view. Back opens the chooser again. Routes such as **Sequence → Track rate** name the view and the row to select. Open **All controls** for the full list. A short View press selects the next instrument.

Holding a performance button triggers its action once. Release and press again to toggle mute or transport. Tap Left or Right for one step on a numeric sound, mixer or tempo control. Hold the direction for ten steps per key repeat. Release and tap again to fine-tune. The same gesture adjusts a performance macro or a modulation route’s depth, offset and limits. On a model or another list of choices, each repeat advances one entry.

In **Instrument**, Up/Down selects a sound control and Left/Right changes it. The two rows below show modulation routes A and B. Each signed value is the route’s current displacement in its destination’s units after smoothing. An enabled source waiting for input shows a dash. The bottom line shows the written or generated pattern, its length in steps, and the instrument’s output peak. Press **View** to follow another instrument. **OK: Steps** opens that instrument’s phrase from a sound control.

In **Modulation**, Left/Right on **Mod route** selects A or B. Down moves through Source, Destination and Depth. The trace shows the selected route’s last 32 display samples (about 1.6 seconds), after smoothing and before combining with another route. The center line is zero. The top and bottom edges represent positive and negative displacement equal to the destination’s full range. Switching routes or instruments clears the trace. The footer shows the effective macro inputs and gesture state. Press OK on **Mod route** to reach the gesture recorder.

In **Scenes**, each tile shows whether a slot is saved, empty, last recalled or queued next. The highlighted tile is the selected slot. Left/Right on **Recall mix** selects a slot, OK recalls it, and **Copy** chooses a destination. A timed fade shows the audio engine’s completion percentage and progress bar. **Blend** opens a manual transition with the same bar.

Click the simulator frame’s D-pad or use the arrow keys to navigate. Escape closes the desktop window. `Assign A` and `Assign B` choose Harmonics, Timbre, Morph, Gain, Delay, Reverb, Low-pass, High-pass, or Drive. In Direct mode the corresponding macro edits that parameter. Synthesis and channel gain are per voice. Master level, delay, and reverb are shared.

Run `just playtest` from the repository root to build the ARM64 AppImage and open Holding Pattern on a persistent Flipper OS simulator. The simulator frame provides the buttons and touchpad. Sound plays through the host output. Run `just playtest-stop` when finished to release the simulator’s RAM. Saved projects stay on its disk. [Simulator setup](Development.md#interactive-simulator)

To test playback from the ARM64 package in the Flipper OS emulator, run `scripts/flipper-emu smoke-audio out/holding-pattern-aarch64.fap.AppImage 2517`. The test saves stereo recordings of play, pause and resume. [Emulator audio instructions](Development.md#test-guest-audio-output)

### Performing with macros

Choose **Touch X** or **Touch Y** as a modulation source and press **OK: XY pad**. Move a finger across the Flipper touchpad, drag across the onscreen pad on desktop, or use Left/Right for X and Up/Down for Y in five-point steps. Rightward motion raises X and upward motion raises Y. Lifting holds the last point. The app reads the named Linux touchpad only while the XY pad or a touch-routed pattern morph has focus. Lift and touch again if a finger was already down when entering the surface. **Center** sets both to 50%. **Done** returns to routing and holds the last position. All instruments share the pad. For example, route X to gain and Y to pan with Unipolar, Replace and 100% depth. Save the project to keep the routes and position after restart.

On the pad, **Record** starts a new two-axis take. Drag or move with the arrows, then press **Loop**. **Overdub** changes the loop slots you touch. **Hold** parks the current pair for manual playing, and **Play** resumes the take. Each Touch route reads its axis from the same sixteen paired positions at its own **Cycle** length. Set matching lengths for X and Y to retrace the recorded path together. Gesture clock, reverse and freeze apply to both the XY path and the existing single-axis gesture. **Gesture take → Clear XY** erases just the XY take. Saving the project retains the path and its playback state.

To let one instrument shape another, select the receiving instrument, set **Source** to **Generator pitch**, and choose the supplying instrument under **Generator input**. Try a muted analog shift register playing alternating low and high notes as the input to the kick’s Gain. Use Unipolar, Replace and 100% depth. The kick follows the generated MIDI pitch (0–127) before transposition or harmony. **Analog tap** reads the selected shift-register tap directly, even when a rest advances the register. **Enigma register** reads the full eight-bit register (0–255). **This instrument** uses the receiving instrument’s own generator. An inactive instrument or unavailable generator leaves the destination at its value from the other controls.

For a shorter repeating phrase, select **Touch X** as the source, **Loop length** as the destination, **Unipolar**, **Replace** and 100% depth. Moving X changes the number of sounding steps and preserves the written phrase. Other sequencing destinations control the track rate, phase offset, rotation, Euclidean hit count, register tap and accent variation. Hit count and register tap act on patterns that use those generators.

On the modulation **Source** row, select **Button View** to use the View key as a gate. For example, set the destination to Gain, polarity to Unipolar, combine to Replace and depth to 100%. The instrument will play at full gain while you hold View and fall silent on release. View still selects the next instrument. The four directions, OK, Back, Esc, Power, Edit and Run are also available. On desktop the five bottom buttons correspond to Z, X, C, V and B. The routing saves with the project and each launch starts with the buttons released.

Choose **Macro A** or **Macro B** on an instrument’s modulation **Source** row to use a performance control as an input. With unipolar polarity, 0–100% spans the full input range. With bipolar polarity, 50% is the midpoint. Depth, curve, offset, limits and smoothing work as they do on other routes. Moving a named macro updates its bindings and every route listening to that control. In simple assignment mode, a movement sends the assigned parameter’s position within its range and holds it until you move that macro again. Simple inputs start at zero.

Load **Experimental** and move **Fracture** on Macro A to drive the first channel and raise FM on the second. **Space fold** on Macro B pans several voices and changes decay and reverb send. Both settings are saved with the project.

Load **Detroit Techno** and scroll down from Tempo to **Macro A** and **Macro B**. Left and Right move the selected macro from 0 to 100%. **Intensity** drives the bass harder, adds hat hits, opens the hat low-pass filter, raises kick gain and reduces reverb. The Detroit hats have per-step probabilities, so repeated passes can differ at the same intensity. **Spatial depth** spreads two voices apart, raises the fourth voice’s reverb send and increases echo feedback.

Press **OK** on a macro to edit its map. Choose a factory macro preset with Left or Right and press OK to load it into that bank. Loading prepares the map. Moving the macro applies its settings to the ensemble. Below the preset, choose Direct or Mapped mode, select a mapping slot and set its enabled state, voice, target, endpoints and response curve. Each factory preset starts with four bindings. On **Mapping slot**, press **OK: Add** to append a disabled binding for the selected instrument. Set its destination and endpoints, then enable it. To remove a binding, turn it off on **Mapping enabled** and press **OK: Remove**. Each bank holds up to 64 bindings. Endpoints use percentages of the target’s range. A lower end than start reverses the control. On **Macro name**, press OK and edit letters with Up/Down and positions with Left/Right. Press OK to finish. Back returns to Tempo. Save from the bass editor to retain both macros, their values and the resulting sound.

## Change one instrument’s timing

Choose an instrument with **Voice**, then select **Sequence → Track rate**. Left and Right choose the duration of one pattern step. Try a sixteenth-note triplet on bass against the quarter-note kick, or a dotted eighth on strings. The pattern joins its new grid at the next matching position. The song and other tracks keep playing.

**Auto** plays sixteenths on kick, hats and written bass, eighths on generated bass, and dotted eighths on strings, matching earlier projects. With swing at 50%, three triplet steps occupy the time of two straight steps of the same note value. Higher swing settings stretch the first sixteenth of each pair and compress the second. Ratchets divide the selected step. **Phase offset** stays in shared sixteenths. Save the ensemble to keep each voice’s rate.

## Read the mixer meters

Select **Mixer → Mixer peaks**. Rows **1–4** or **5–8** follow the selected instrument and show its bank of active channels after gain, pan, mute, solo and filtering. **L** and **R** show the stereo master after effects and limiting. Read the bars on the −60 to 0 dBFS scale. Peaks fall at 20 dB per second. **OVER** stays visible for one second when either master channel reaches full scale before the limiter. Use **Voice** and **Mute** here to hear and see one instrument drop out while the others play.

## Set the audio buffer

Select **Project / settings → Audio buffer**. Left/Right selects **Default**, **128** or **256** frames. The panel saves this device setting immediately. Restart the app to open the output stream with the new setting. **Default** lets CPAL and the audio device choose. If audio fails to open, select **Default** on the panel and relaunch.

On **Project / settings → Audio buffer**, press **OK: Stats** to open **Audio health** during playback. **Buffer** shows the smallest and largest callback sizes observed since launch. **Mean / max** shows callback render time in milliseconds. **Underruns / late** counts stream underruns and callbacks that exceeded their audio time budget. Readings refresh twice a second. **OK: Buffer** returns to the setting. A dash means a measurement is unavailable.

At 48 kHz, 128 frames represent 2.67 ms of audio and 256 frames represent 5.33 ms. The playback summary reports the requested size, smallest and largest callbacks received, left/right sample peaks, render times and missed deadlines. Run `target/release/holding-pattern --play-voices 8 8 3576` to measure eight-voice playback with the saved setting.

## Set the tempo and restart playback

Select **Live → Tap tempo** and press **OK** on successive quarter notes. The second tap sets the tempo. Further taps average up to four beat intervals. A pause longer than 1.5 seconds starts a new tap sequence. The normal project save retains the resulting BPM.

Press **Down** again for **Restart** and press **OK** to play from beat 1 with the ensemble’s original generator seed and current settings. Left or Right on that row selects **Stop & rewind**. Press **OK** to cancel pending scene recall and park at beat 1. **Play** starts from there. The **Pause** soft key holds your current position. The header shows the bar and beat from the audio engine. Below Restart, **Swing** sets where the second sixteenth lands in each eighth-note pair. 50% gives even timing. At 75%, the first sixteenth lasts three times as long as the second. Live swing edits take effect at the next pair.

**Beats per bar** and **Beat unit** set the time signature. Select 1–16 beats and a half, quarter, eighth or sixteenth note as the beat unit. BPM always counts quarter notes. Changing the meter regroups the elapsed steps in the bar/beat display. Patterns continue at their own lengths. Save the project to retain swing and meter.

## Change the number of generated hits

Choose an instrument with **Voice**, then select **Sequence → Generated hits**. In **Auto** the voice plays its original seeded rhythm. Left or Right selects one fewer or one more hit than the displayed count. A fixed count distributes that many hits across the voice’s cycle, up to one per step. Five hits over 16 steps have gaps of three or four steps. Adjust during playback to hear the new distribution from the current step.

Set zero for silence or press Left again for **Auto**. **Loop length**, **Phase offset** and **Rotation** still control the same cycle. A shortened cycle caps the sounding count at its length. On the bass voice this control also sets the density in **Euclidean rhythm** mode. Save the project to recall the choice.

## Combine written and generated patterns

Enter a phrase in **Instrument steps**. Select **Sequence → Pattern source**. Use **View** to select the instrument and Left/Right to change its source during playback. The **All controls → Bass source** shortcut still addresses channel 3.

- **Written** plays the notes and rests as entered.
- **Generated pitch** uses each entered note as a trigger for a seeded shift-register melody. The instrument’s pitch mode, key, octave limits and transpose apply to that melody. Written rests stay silent.
- **Euclidean rhythm** plays the entered pitches in order on the pulses set by the selected instrument’s **Generated hits**. With Auto, the bass uses seven pulses capped at the loop length. Empty steps are skipped when reading the melody. The sequence of pitches can span several rhythm cycles before repeating.
- **Brownian pitch** draws from the sounding notes in phrase order. The first hit plays the first note. Each subsequent hit has a 50% chance to move forward, 25% to repeat, and 25% to move back, wrapping at either end.
- **Weighted pitch** draws from the same notes using their **Accent** values as relative weights. A note with accent 80 is four times as likely as one with accent 20. Zero excludes a pitch from the draw. The triggering step still supplies the playback accent and articulation. Try C, E and G with accents 80, 20 and 40, then freeze a pitch and capture the cycle.
- **Arp up**, **Arp down**, and **Arp pendulum** order the distinct sounding pitches from low to high, high to low, or back and forth with each endpoint played once. For C, E and G, Pendulum plays C–E–G–E–C. Written rests stay in place. Repeated notes create extra triggers. Ratchets repeat the pitch selected for that trigger. Freeze holds it, and Mutate advances the next attack by an extra position.

In **Sequence**, choose **Accent variation** just below **Pattern source**. Left/Right sets the maximum change to each accent in five-point increments. At 30%, an accent of 50 can play anywhere from 20 to 80. Each cycle draws from the project seed independently for each instrument. The same control works with written notes, an arpeggio or a generated rhythm. **Freeze** repeats the current cycle’s accent choices. **Capture cycle** writes the accents you heard into the steps and returns variation to zero so the captured phrase repeats exactly. Save from the editor to keep it across restarts.

In **Sequence → Pattern source**, select **Analog register**, then scroll to **Register tap**. Tap 0 plays the current input pitch. Tap 3 reads the pitch sampled three instrument steps earlier. Each clock advances the register, even on a rest. A written rest holds the input pitch and keeps the output gate closed. Generated parts sample a seeded pitch stream and play it on the instrument’s Euclidean rhythm.

Taps range from 0 to 32. On startup, a delayed tap stays silent until a pitch reaches it. **Freeze** holds the register while the pattern keeps time. Changing the tap while frozen lets you hear other stored pitches. Project, phrase and instrument saves retain the tap setting. Capture a cycle to retain the actual notes.

Choose **Settling pitch** under **Pattern source** for a melody that gradually repeats. On a written part, sounding steps draw from the notes you entered and keep their own timing and expression. On a generated part, the channel plays its Euclidean rhythm using an octave of pitches. Every pass fixes another group of step positions. From the fifth cycle the melody repeats, including any written probability choices. **Mutate** starts a new set of draws for that channel. Freeze holds the current cycle, and Capture turns a pass into editable notes.

Choose **Drum fills** under **Pattern source** to add quieter pickups to the last quarter of every fourth track cycle. On a written part, a pickup plays the preceding drum note on an empty step. The last empty step sounds when it falls at the cycle boundary. An empty phrase stays silent. Freeze during a fill cycle to repeat it, or capture that cycle to edit the pickups as individual notes.

To keep a written melody while changing its register, select **Evolving octaves** under **Pattern source**. Each sounding step can stay in place or move one octave up or down. Its rest positions, timing, velocity and ratchets stay attached to the written phrase. Freeze repeats the current cycle’s octave choices. Switch back to **Written** to hear the original register, or capture a cycle to edit the pitches you heard. Octave limits and voice leading still apply after pitch selection.

With **Instrument pattern** set to generated, the pitch selectors and arpeggiators use the channel’s Euclidean rhythm and a built-in octave of pitches. Weighted favors the root and fifth. Freeze holds the selected pitch while its rhythm continues. The project seed reproduces the choices from transport restart.

In the hybrid modes the triggering step supplies its accent, velocity, probability, note duration, gate length, ratchets and sound locks. Switch back to **Written** to hear the original phrase. Saving retains both the selected source and the editable notes.

In **Sequence → Trigger chance**, set the percentage of otherwise sounding triggers that play. The same control is available as a modulation destination and in mapped macros. At 0% the instrument skips every new strike. At 100% it plays the original pattern, including each step’s own chance and ratchets. Between those settings, each accepted strike keeps its programmed repeats. **Freeze** repeats the same trigger decisions on successive cycles. Capturing a cycle writes those decisions as notes and rests.

To move between mixes using a modulation source, choose **Scene position** as the route destination. In **Scenes → Route to mix**, choose a saved slot with Left/Right and press OK to take the starting mix. The route moves between that start and the saved scene within its capture scope. The panel shows the effective blend and the base value. Left/Right changes the base by five percentage points. OK saves the active blend for restart. Back holds the current mix and releases the route. Mutes and solos switch on a bar boundary while playing.

In **Sequence → Ratchet shift**, add or remove up to three hits per sounding step. A shift of +1 turns two hits into three. The result stays within one to four hits, and rests stay silent. You can also select Ratchet shift as a modulation destination or bind a macro to it. Each step keeps the count it had at onset, even if you move the control during its repeats. Capture writes the resulting counts, clears the shift and bypasses routes targeting it. Revert restores the prior phrase and those route enable settings.

## Capture an instrument while it plays

Select **Sequence → Capture cycle**. Use **Voice** to select the instrument. The **All controls → Capture bass** shortcut always captures channel 3. Choose **Last complete** for the latest full cycle, **Previous cycle** for the one before the currently playing cycle, or **Current cycle** or **Next cycle** to capture a specific pass. Choose **Last two** or **Last four** to join consecutive cycles into one phrase of up to 128 steps. Press OK. If the requested steps are still playing, the panel waits for the cycle to finish. Press OK again to cancel.

Capture opens the selected instrument’s editor with the notes, rests, accents, velocities, note durations, gates, ratchets and patch locks that the sequencer produced. Probability decisions become written hits or rests. Channel transposition and register controls stay live. The editor and pattern files support pitches through MIDI 127, including upper notes from generated melodies. A generated bass on its Auto eighth-note grid keeps that timing when converted to written notes. Edit and save from the panel as usual. In the same edit session, **Tools → Revert** returns to the pre-capture generator or hybrid pattern. **Undo** and **Redo** step through capture and subsequent edits.

## Replay a generated phrase

Select **Project / settings → Seed**. Left/Right changes the ensemble seed by one. The generated tracks take up the new sequence at the current transport position. Authored bass notes keep their pitches. To hear the sequence from its beginning, use **Restart**. Save the project to recall the seed on the panel or export it with the ensemble.

For an offline replay, run `target/release/holding-pattern --render-project ensemble.json replay.wav 16`. The renderer resumes the saved generator and clock position when available. Supply a seed as the final argument to render from beat one. Older projects start with seed 3576.

## Change key during playback

Select **Project / settings → Global root**. Use Left/Right to change the root. Choose **Global scale** in the same view. For **Key change**, open **All controls**. Choose Immediate, Step, Beat or Bar to set when the shared key takes effect.

### Write a chord progression

Select **All controls → Progression**. Set its length to 1–4 chords. Select a slot under **Edit chord**, then set its root and quality. Roots are stored relative to the shared tonic. Each chord lasts 1–16 bars in the project meter.

Set a melodic instrument to **Global** to fit its notes to the shared scale and then to the nearest chord tone. Auto applies this to generated melodic parts. Local and Bypass keep their own pitch behavior, and Auto preserves written notes and percussion. Save the project from the editor. Set the progression length to Off to hear the shared scale alone and retain your chord definitions.

Use **Voice** to select an instrument, then choose **Chord voice** for its part. **Nearest** follows the closest chord tone. **Root**, **Third / sus**, **Fifth** and **Seventh** keep the instrument on that member of each chord in a register near the played note. The third part takes the suspended note in a sus chord. The seventh part doubles the root when the chord is a triad. Set **Key change** to **Immediate** for harmonic edits to reach the next trigger, including triplets between sixteenths. Step, Beat and Bar defer edits to the corresponding boundary. Enter different registers or adjust each instrument’s octave limits to spread the voices or put the third or fifth in the bass.

The **Ambient** factory ensemble changes harmony every four bars at 58 BPM, moving through D minor 7, G major, E minor 7 and A minor 7.

Select a voice and use **Pitch mode** to choose its behavior. Auto follows the shared key for generated melodies and preserves entered bass notes and percussion pitches. Global applies the shared key to the selected voice, Local uses its **Local root** and **Local scale**, and Bypass preserves the source pitch. For Global and Local, the sequencer fits a C-relative note to the scale, resolving ties downward, then transposes it by the root. Saving the project retains the original pattern for later edits.

Choose **Custom** in **Global scale** or **Local scale**, then press **OK** to edit its notes. Left/Right selects a pitch class. Up includes it and Down removes it. **Root only** starts a one-note scale, **Minor** restores the minor intervals, and **Done** returns to the performance panel. Each channel keeps its own local selection. Changing the root transposes the selection, and edits to the global scale follow the selected Step, Beat or Bar boundary.

Choose an instrument with **Voice**, then select **All controls → Lowest octave**. Down moves to **Highest octave**, then **Voice leading**. Left/Right edits each setting. The inclusive range folds notes by whole octaves after key and transpose changes (C4 is MIDI 60). Turn voice leading on to choose the octave closest to the last note that played on this channel. A tie goes to the lower pitch. Rests preserve the reference note and the saved pattern keeps its written pitches.

## Give instruments different loop lengths

Select an instrument with **Voice** (bass is voice 3). Select **Sequence → Loop length**. Left/Right changes the cycle by one step, from 1 through 128. OK advances to the next multiple of 16 and wraps from 128 to 16. Down selects **Phase offset**, which delays that instrument by up to 127 sixteenths relative to transport start. Generated instruments retain their own step rates. In the bass editor, the step counter shows the active length and the pattern strip shows the current group of up to 16 steps.

Shortening a bass loop preserves notes beyond its end. Lengthening it brings them back. Phrase transformations act on the active length. Save the project to keep lengths, phase offsets and notes.

## Enter and keep a bass phrase

Press **OK** on the performance panel to open the bass editor. A new bass phrase starts at 16 steps and can grow to 128. Left and right select a bass step. Up and down change pitch by one semitone. On a rest, either starts at C2. **Note/rest** toggles the selected step. The first note edit replaces the generated bass with the authored phrase. The kick and the other channels keep their place. **Model −/+** changes the bass sound during playback.

The note and expression editors show 16 steps at a time. A high mark means a high pitch, a dash means a rest, the outline selects the step you are editing, and the underline follows playback. **Written** shows authored notes before probability and pitch processing. **Last cycle** shows the most recently completed generated cycle. The hit count covers the visible page. Left/Right crosses page boundaries, and clicking a cell selects it without changing its pitch.

To accent individual bass notes, select **All controls → Bass steps**, choose **Accent** with Left/Right, then press **OK**. Left/Right selects the step. Up/Down changes its trigger level by one percentage point. The **−10** and **+10** buttons make larger changes. The range is 0–100% and the starting level is 88%. **Note/rest** lets you enter a note on an empty step. Accent edits support undo, redo, and project save. Rotating or reversing the phrase moves each accent with its note.

For occasional bass notes, choose **Chance** in **Bass steps**. Set a trigger probability for the selected step using the same controls. At 0% its pitch stays in the phrase and the step is silent. At 100% it plays every cycle. Intermediate values use the project seed. **Freeze** on the bass voice repeats the current cycle’s trigger choices. **Restart** replays the seeded sequence from the beginning.

Choose **Ratchets** in **Bass steps** to divide a step into 1–4 equally spaced triggers. Left/Right selects the step and Up/Down sets its count. Each repeat uses the same pitch and accent. Swing changes the time available inside the step, and a missed probability check skips the whole group. The Electro ensemble uses a double hit on step 3 and a triple on step 13.

For a change in tone on a particular bass note, choose a sound lock in **Bass steps**. For example, use **Timbre lock** to brighten one note or **Model lock** to give it a different Plaits model. In the editor, **OK** copies the live instrument value to the selected step. Up/Down and **−10/+10** change it. Press **OK** again to return to **Off**. A locked value of **0%** is valid. Each trigger uses its own settings, including ratchets. With two voices enabled, the earlier note keeps its tone while the next note sounds. Detroit Techno uses brighter timbre on steps 4 and 12.

Press **Tools** (Z on desktop) to transform the whole bass phrase while the ensemble plays. Left/Right rotates the steps, Up/Down transposes non-rest notes by a semitone, and OK reverses the step order. **Undo** and **Redo** cover up to 64 edits per instrument, including changes to **Track rate**, **Phase offset**, **Length**, and **Rotation** made on the performance panel. Open the instrument’s phrase tools to step through those edits. Switching instruments keeps their histories. Loading a project starts fresh undo histories. **Revert** restores that instrument’s reference phrase, model and sample slot. Its first edit keeps the starting reference. **Save** and autosave store both the current take and the reference, so you can revert after switching instruments or restarting. **Commit** replaces that instrument’s reference with its current take and clears its session history. **Done** returns to note entry. Use the physical **Back** button or Backspace to leave the editor.

Select **Sequence → Phrase range**, choose the instrument with **Voice**, then press **OK**. For bass alone, you can also use **All controls → Bass phrase range**. Set the inclusive **First step** and **Last step** with Left/Right. Down selects the next field. The −16 and +16 buttons move an endpoint a bar of sixteen steps at a time, and **All** selects the entire active pattern. **Up/down tool** chooses semitone, octave, accent, chance or ratchets. Press **Tools** or OK, then Up or Down to apply that adjustment. Accent and chance change by ten percentage points, ratchets by one. These adjustments skip rests. Rotate and Reverse move all step data together inside the selection. **Back** returns to the endpoints without clearing undo history. **Done** returns to note entry, where **Save** stores the edited project.

**Pitch order** changes the melody across the sounding steps of the selection. Up moves each pitch to the next attack and wraps the last to the first. Down moves them back. OK reverses the pitches. Rests, timing, expression and patch locks keep their step positions. Left/Right still rotates whole steps. The browser’s range editor exposes the same operation as `pitch_order`. [Register a sequence transformer](Development.md#register-a-sequence-transformer)

The Sequence view’s pattern source selects a compiled event generator. Desktop playback, the offline renderer and the Flipper build use the same generator for each source. [Register an event generator](Development.md#register-an-event-generator)

The Modulation view uses the same 42 source choices on desktop and Flipper OS. Oscillators and random curves sample at the selected control rate. Live sources use the current note, control or transport state when the route is applied. [Register a modulation source](Development.md#register-a-modulation-source)

In the Instrument view, **Channel sound** selects Plaits or a sample slot. Both use the same sequencer, live note input and channel mixer. [Instrument engine interface](Development.md#register-an-instrument-engine)

**Substitute** cycles each sounding note through the distinct pitches in the selection. Up chooses the next higher pitch and wraps the highest to the lowest. Down reverses it. For example, C4, rest, E4, G4 becomes E4, rest, G4, C4. Each step keeps its accent, chance, repeats and locks.

**Density** adds or removes one sounding step per press within the selected range. Up fills the rest farthest from an attack, repeating the preceding pitch around the loop. An empty selection starts on C4. Down removes the most closely spaced attack, keeping the earlier attack when distances tie. Each step keeps its own timing, expression and patch locks. The panel shows the number of sounding steps, and Undo restores the previous phrase.

**Swing** nudges sounding notes on the second, fourth and subsequent even-numbered steps of the selection. Up delays each by one transport pulse and Down advances it, within the signed timing range. The first selected step anchors the pairs. **Gate** lengthens or shortens each selected attack’s gate by ten percentage points, from Free (0) to 100% per ratchet. Both tools preserve rests and support Undo, Redo and reference recovery.

**Duplicate/cut** changes the active loop length. Up inserts a complete copy immediately after the selection and shifts the later steps along. If the whole copy would exceed 128 steps, the panel reports the limit. Down removes the selection and moves the removed steps just beyond the new loop end. Cutting the entire loop leaves its first step playing. Pitches, rests, expression and sound locks move together. Undo restores the complete phrase, including hidden steps overwritten by an insertion.

**Stretch/halve** changes the spacing of attacks in the selected passage. Up doubles its length by inserting a rest after each step. Down compresses each pair to one step, keeping the first sounding note and its settings. An odd final step survives. Later notes shift to follow the resized passage. Timed notes stretch up to 128 steps or halve to the next whole step. Free notes keep their natural release. The selection follows the new length, and Undo restores the original, including notes that shared a pair.

**Fill** writes pickups into rests inside the selection. Up makes a busy fill (75% chance per rest), Down a sparse one (25%). Both fill the last available rest. Each pickup repeats the preceding pitch in the loop with a seeded 55–79% accent. A silent loop starts on the instrument’s default pitch. Existing notes keep their settings, and new pickups inherit the step’s velocity, probability, ratchets, timing and sound locks. Undo and replay with the same seed and selection to reproduce a take.

**Glide** slides from the last pitch on the allocated voice to the selected note. In **Phrase range**, Up adds 25 ms and Down subtracts 25 ms on sounding steps, up to 250 ms. In **Bass steps** or the selected instrument’s step editor, choose **Glide** to set an individual step in milliseconds. Zero gives an immediate pitch change. The first note starts at its written pitch. Glide affects both Plaits pitch and sample playback speed.

**Mutate** varies the pitches of one quarter of the eligible attacks, rounded up. Up edits inside the selection. Down protects the selection and edits outside it in the active loop. Each chosen pitch moves by 2, 5, 7 or 12 semitones, turning inward at the pitch limit. Timing, rests, patch locks and expression stay with their steps. Press again for another variation, or Undo and repeat to reproduce the same take.

**Shuffle** reorders complete steps, including rests and sound locks. Up moves every selected step to a different position when the selection has at least two steps. Down reverses that shuffle for the same instrument, endpoints and project seed. **Humanize** adds a seeded timing variation of up to three clock pulses per sounding step. Down applies the opposite variation. Repeated edits stop at the ±12-pulse limit. Undo restores the previous timing exactly, including at the limit.

**Interleave** alternates steps from the first and second halves of a selection. For six steps, Up plays 1, 4, 2, 5, 3, 6. Down restores the original order. **Repeat half** copies the first half forward with Up or the last half backward with Down. **Ping-pong** mirrors the chosen half into the other half. On an odd-length selection, the middle step stays in place for Repeat half and Ping-pong. Each copied step carries its rest or pitch, expression, timing and sound locks. Use Undo to recover an overwritten half.

**Octave dist.** moves every second sounding note in the selection up or down an octave. Rests do not count. **Harmonic 3rd** moves each sounding note two degrees up or down in the instrument’s local or shared scale. In C minor, C–E♭–G becomes E♭–G–B♭. A note stays in place if the full interval would exceed the editable register. Both tools keep each step’s timing and expression and support Undo.

For melodic variations, choose **Invert**, **Spread**, **Degree** or **Snap to key** on the same row. Invert reflects intervals around the first sounding step in the selection. Spread Up doubles those intervals and Down halves them, rounding half-semitones away from the pivot. Degree steps to the next or previous scale member. Snap moves toward the nearest scale member in the chosen direction, holding notes already in key. Both use the local key in Local pitch mode and the shared key otherwise. Global and Local keep written notes root-relative so playback applies the root once. All four tools preserve rests. Undo restores clipped notes exactly.



Press **Save** in the editor to store the ensemble in one local slot. The next panel launch restores the bass phrase, all channel settings, tempo, transport, master level, effects, and macro assignments. Older bass-only slots open with the demo’s surrounding settings.

Save also stores the generator registers, clock position, modulation and pending ratchets from the audio engine. Pause before saving to reopen at the same spot and use **Play** to continue. Voices and effect tails start fresh when you reopen the app.

The panel checks for project edits every two seconds and writes changed settings to a separate recovery file. On restart, **Recovered autosave** means the latest checkpoint is open. Press **Save** to make it the manual save. If the recovery file is unreadable, the panel reports the failure and opens the last valid manual save when available. An abrupt stop can lose changes since the last checkpoint.

With the panel closed, transfer a project using `target/release/holding-pattern --export-project ensemble.json` and `target/release/holding-pattern --import-project ensemble.json`. Export includes the latest valid checkpoint. Import validates the source before replacing the destination slot. Versions 1 through 6 migrate during import. The format reference covers field names, step encoding, migration and recovery. [Project file format](Project-format.md)

To start from silence, open **Project / settings** from Views and select **Blank** on the **Ensemble** row. Press **OK** to load it, then **OK** again in Live to edit bass. The bass starts with sixteen rests and the other three voices start muted. Enter notes, or return to the performance panel to unmute a generated accompaniment. The previous saved project stays on disk until you press **Save**.

### Keep multiple projects on the panel

To save the current ensemble during playback, select **Project / settings → Save project** and press **OK**. The panel shows the project name and confirms **Saved project** when the write succeeds. This updates the manual project that the panel restores on launch. Use **My projects → Save copy** to keep a numbered version.

Open **Project / settings** from Views to reach **Ensemble**. Select **My projects** with Left/Right (one Left from Blank), then press **OK**. Left/Right browses 16 independent slots while the current ensemble plays. **Name** edits the copy name with the D-pad. **OK** finishes the name, and **Save copy** stores the current ensemble in the selected slot. For an occupied slot, check the stored name and press **OK: Replace**. Back cancels.

**Load** or **OK** opens the selected copy at its saved musical position, playing or paused. Copies without a checkpoint start at beat one. The bass editor’s **Save** updates the working project. To update a library copy, return to **My projects** and save to that slot. The library files are portable JSON under `projects/project-01.json` through `project-16.json` in the application data directory. You can place a versioned exported project at one of these paths for panel recall.

### Play a factory ensemble

Open **Project / settings** from Views. On **Ensemble**, Left/Right browses the six factory projects during playback. **OK** loads the selection at beat one and opens Live. Press **OK** again to edit bass. **Save** stores your edited copy in the project slot. Loading the same factory choice again opens the original arrangement.

| Ensemble | What to try |
| --- | --- |
| Blank | Enter a bass line from silence, then unmute a generated accompaniment. |
| Berlin School | Hear the seven-step pendulum bass against a descending upper arpeggio on five of eleven dotted-eighth steps, a held A1 drone and a thirteen-step accompaniment at 94 BPM. The arpeggios move through Am7, Fmaj7, Dm7 and Gsus2 every four bars against a half-note stereo delay. |
| Detroit Techno | Play the syncopated bass against the written four-on-the-floor kick. Listen for the pickups at the end of bar four and the three-part C minor and F minor stabs on instruments 4–6. On **Recall mix**, choose slot 1 for build, 2 for peak or 3 for breakdown and press **OK**. Each takes effect on the next bar. The build mutes the hats, the peak opens the chord stabs, and the breakdown drops kick and bass. Recall slot 2 again to bring them back. |
| Ambient | Let the four unequal cycles run at 58 BPM. Listen for the drone timbre and string morph moving in opposite directions over eight beats, with a four-beat pan sweep on voice 3. |
| Electro | Follow the authored two-operator FM bass against the displaced kick and nine-step snare cycle. Three bass pickups have a chance to drop out. |
| Experimental | Hear the 7/8 meter against 11-, 17-, 13- and 19-step cycles on noise, particle, wave terrain and modal voices. |

The [factory files](../factory) also work with the project renderer. For example, run `target/release/holding-pattern --render-project factory/detroit-techno.json detroit.wav 16`.

## Reuse an instrument pattern

Select **Sequence → Pattern library** or **Instrument → Pattern library**, choose the instrument with **View**, then press **OK**. The **Sequence → Bass patterns** shortcut also opens the shared library for channel 3. Use Left or Right to choose one of 16 slots. **Name** edits the copy name with the arrows. Press OK to finish naming, then **Save copy**. An occupied slot requires **OK: Replace**. Browsing to another slot cancels replacement. To duplicate a phrase, save the current phrase to a different slot.

To try a transfer, save a Keys phrase, return to **Pattern library**, select Strings, open the slot and press **Load**. Playback continues and the Strings editor opens on step one. The copy carries the notes, expression, source and grid. Strings retains its sound, mixer settings, harmony and generator stream. The same slots are available in other ensembles. Use **Tools → Undo** to restore its previous phrase or **Save** to keep the working ensemble. To transfer a slot between installations, use `--export-pattern SLOT FILE` and `--import-pattern SLOT FILE`.

### Morphing two phrases

Select **Sequence → Pattern morph**. Select the instrument with **Voice** and open it with **OK**. Its current phrase is A. Use Up/Down to choose a saved pattern slot for B. If either phrase uses its live generator, the panel selects **Generator**. Capture a cycle when you want to blend the generated notes themselves. Left/Right moves the blend in five-point increments during playback, and the **A 0%** and **B 100%** keys audition the exact endpoints.

**Mode** cycles through seven ways to blend two written phrases. **Substitution** gradually replaces complete steps, including rests, timing, velocity and sound locks, in a repeatable order based on the project seed. **Scale pitch** moves shared attacks toward the target pitch through the instrument’s local or shared scale. **Rhythm** brings in the target’s attacks, rests and articulation while keeping A’s pitch where both phrases play a note. In these modes, the preview changes length gradually and repeats each input on its own grid. **Structure** fits both phrases to the changing loop length, repeating or skipping steps in order. It plays the beginning of A and progressively replaces the ending with B, carrying timing, expression and sound locks with each step. **Probability** gives each step an independent chance of coming from B. At 50%, a short loop can contain more or fewer than half its steps from B. Press **OK** to redraw at the current amount. Moving back to an earlier position reproduces the same phrase within a take. **Apply** keeps the take you hear.

**Generator** moves the cycle length, Euclidean hit count, rotation, phase offset and analog register tap between configurations. It fits the step duration to the nearest supported clock division. At halfway it switches the generator algorithm and note source to B. Auto timing follows the receiving instrument and Auto hits follow its generator role. You can use a live generator at either end of the blend.

**Composite** fits two written phrases to the new length and combines the beginning of A with the end of B. Shared attacks move through the scale. Accent, trigger probability, timing offset and ratchet count move between their endpoint values, while gates, velocity and sound locks follow the chosen event. Generator settings move with the blend, including on hybrid parts.

The A–B strip below the target controls shows the current blend. Its marker follows the audio clock during a timed transition and stays hidden for an empty target slot.

For an automatic transition, use Left/Right **before opening Pattern morph** to choose 1, 2, 4 or 8 beats, bars or seconds. In the browser, press **B 100%** to move to B over that duration. Press **A 0%** to turn back from the current position. Beats follow the meter’s beat unit and the current tempo. Beat and bar moves hold while transport is paused. Seconds elapse with the audio sample clock. **Apply** captures the current position, including during a transition. **Manual** retains immediate endpoint jumps.

Choose **LFO 1 beat**, **LFO 2 beats**, **LFO 4 beats** or **LFO 8 beats** to cycle between both patterns. Each setting gives the duration of a full A–B–A triangle in transport beats. Press **B 100%** to start from the displayed position moving toward B, or **A 0%** to move toward A first. The LFO follows tempo changes and holds during a transport pause. **Apply** captures the displayed blend. Back cancels the preview.

To control the blend from an instrument’s modulation routes, choose **Morph position** as the route destination, then select **Routed** on the Sequence page before opening Pattern morph. Press **B 100%** to follow the effective position or **A 0%** to follow its inverse. A full-depth unipolar Replace route maps the source across the entire blend. With Touch X or Touch Y selected, drag across the preview to play the blend. **Apply** captures the current phrase.

To play a pattern morph from scenes, set **Morph position** on Sequence for each instrument, then capture a scene with **Morph** in its scope. Repeat at a second position in another slot. Choose **Scenes** on the Pattern morph row, open it, choose the target phrase and press **B 100%**. Down recalls the next occupied scene and Up recalls the previous one. The selected recall timing applies, including a fade over the chosen number of bars. **A 0%** inverts the scene positions. OK saves the performance, including its scenes.

While a timed, repeating or routed morph is active, press **OK** to save the running performance. Reopening the project returns to the preview with both endpoint phrases, even if its target slot has changed. A repeating morph resumes on the saved slope. A timed move finishes its remaining interval. A routed morph resumes following its input. Offline project replay includes the active morph. Rendering a scene chain starts its morph at the beginning and applies each scene on the chain clock. **Apply** still captures an editable phrase, and **Cancel** restores the original instrument. Autosave also checkpoints an active performance.

To perform the factory example, load **Berlin School**, open **Sequence** from the Live view chooser, select Bass on **Pattern morph**, and choose **4 bars**. Open it and press Up once from slot 1 for **Berlin answer**, the bundled thirteen-step descending arpeggio. Select **Scale pitch** with Mode and press **B 100%**. At 94 BPM the seven-step bass moves toward the new phrase over about ten seconds while the drone and upper arpeggio continue.

**Cancel** returns to A. **Apply** opens the audible blend in the editor, where **Undo** restores A and **Save** keeps the result after restart. The target slot stays available for the next performance. Autosave retains A during an uncommitted preview.

### Reuse an instrument in another ensemble

Choose the source channel with **Voice**, open **Pattern library** and press **Instr.**. Select one of the sixteen instrument slots, use **Name** to label it and press **Save copy**. For an occupied instrument slot, press **OK: Replace** to confirm. To use it elsewhere, open another project, select the destination channel, return to **Instr.**, choose the saved slot and press **Load**. The channel takes the copy’s name, Plaits patch, voice allocation, phrase, generator configuration, local pitch settings, modulation routes and mixer settings. Playback continues. Save the destination project to keep the change after restart.

The instrument uses the receiving ensemble’s transport, global harmony, seed, gesture loop and shared effects. An automatic track rate becomes explicit when moving the instrument to a different channel. The generator keeps the source role’s rhythm defaults and Enigma random stream for the project seed. Saving also captures this instrument’s destinations in macro banks A and B, including disabled bindings, endpoint ranges and curves. Loading replaces the receiving channel’s destinations in those banks. Existing banks retain their name, mode, value, shared effects and bindings to other channels. An empty bank takes the source macro’s name, mode and value. Move the macro to apply its settings. Instruments saved by earlier builds retain the receiving project’s mappings. To exchange a slot between installations, use `--export-instrument SLOT FILE` and `--import-instrument SLOT FILE`.


## Record a live performance

Select **Live → Record master**. The row shows whole MiB available on the filesystem that holds the recordings folder. Press **OK** to start. The header displays elapsed recording time while you edit the performance. Return to **Record master** and press **OK** to finish. Quitting the app normally also finishes the take. Playback continues while the file is written.

In Live or Mixer, select **Master to Files**. Left/Right chooses a finished recording. Press **OK** to copy the original stereo WAV to `~/Files/`. Repeated exports produce numbered copies. You can also access the original WAV in `$XDG_DATA_HOME/pulse-garden/recordings/` (normally `~/.local/share/pulse-garden/recordings/`). Each take has its own timestamped filename. Audio is 48 kHz stereo, 16-bit PCM and uses about 11 MiB per minute. A file ending in `.part` is an unfinished take. If the recording volume fills, free space on that volume and press **OK** on **Record master** to start a new take.

To capture the seeded demo through the host audio device, run `target/release/holding-pattern --record take.wav 8 3576` with a new filename.

### Record musical events for replay

In **Live** or **Mixer**, select **Performance take** and press **OK**. Play, edit parameters or patterns, and recall scenes as usual. Press **OK** on the same row to finish. The panel saves `performance-<timestamp>.jsonl` in the recordings directory. You can start or stop **Record master** independently, including while a performance take is running.

On the panel, move down from **Performance take** to **Take to WAV**. Left/Right selects a finished take by its filename (the panel shows the timestamp for its own recordings). Press **OK: Export** to render to `~/Files` while the current ensemble plays. Repeated exports create numbered copies.

From a shell, render a finished take to a new stereo WAV with `target/release/holding-pattern --render-take TAKE.jsonl NEW.wav`. The take includes the starting generator and transport checkpoint. Its timestamps count frames at 48 kHz. The renderer reuses installed sample slots, so a take using user samples needs the same samples on the replay system. Start the take before the first note to capture its attack. A replay started midway through a sound begins with fresh synth voices and effect tails. The stereo WAV preserves the original audio in that case.

## Filter one instrument

Choose a voice. Select **Mixer → Low-pass** or **Mixer → High-pass**. Each starts at **Off**. Right moves the cutoff inward one semitone per press, darkening the sound with Low-pass or thinning the bass with High-pass. Left opens the filter and eventually bypasses it. The panel displays the cutoff in Hz.

Both filters feed the dry mix and that instrument’s delay and reverb sends. Previously generated effect tails continue to decay. Assign a cutoff to Macro A or B for performance. Capture an FX scene to recall the cutoff settings across all eight instrument slots, or save the project to retain the live settings.

## Drive one instrument

Choose an instrument with **Voice**, then select **Mixer → Drive**. Left and Right change saturation in 1% steps. At 0% the stage passes the original signal. Higher settings push the instrument into soft saturation before its filters, meter and effects sends. Select **Mixer → Mixer peaks** to watch the change in level. Assign Drive to a macro for live edits or capture an FX scene to restore the amounts across all eight instrument slots. [Channel processor order](Development.md#register-a-channel-audio-processor)

Select **All controls → Echo time**. Classic uses 187.5 ms on the left and 281.25 ms on the right. Choose Free for a shared stereo delay of 5–1000 ms, set on the next row. The five rhythmic choices follow tempo from sixteenth to half notes, including dotted eighths. Changing time glides the read heads over 20 ms and preserves the tail.

**Echo feedback** sets repeat level from 0–95%. **Echo crossfeed** sets how much of each repeat goes to the opposite channel. At 100%, a sound sent from one side echoes back and forth. **Echo low-pass** darkens successive repeats while leaving the dry sound and first echo intact. All five settings save with the project and mixer scenes. Feedback, crossfeed and filter cutoff can also be assigned to either macro.

Select **Mixer → Chorus**. Left and Right blend in a five-voice FunDSP chorus on each side of the instrument mix. The left and right modulation differ, so a centered instrument spreads across the stereo field. The following row, **Master drive**, applies soft saturation to the combined instruments and effects before the limiter. Both controls start at 0%, can be assigned to performance macros, and save with mixer scenes and projects.

Select **Modulation → Mod route**. Choose the voice and slot (1 or 2). The following rows set **Source**, **Destination**, **Depth**, **Cycle** and the project-wide **Control rate**. Try Sine on bass Timbre at +25% over four beats. Off disables a slot. Sine, Triangle, Sawtooth and Square share the transport phase across voices. Sample & hold picks a seeded value at the start of each cycle. Smooth random glides between the same values. Each voice and slot gets its own repeatable sequence. A negative depth reverses the motion. Each percentage is a fraction of the destination’s full range. Two routes can add to the same destination, with the combined result bounded by its limits. Turning both sources off restores the current base value. Pause holds the phase and Restart begins at phase zero.

To modulate a shared effect, open **Modulation → Destination** on any active instrument. Choose Master, Delay, Reverb, Chorus, Master drive, Echo feedback, Echo crossfeed, Echo low-pass, Echo time or Free time. The shared delay and reverb destinations change the whole ensemble’s return levels. The send destinations control how much signal one instrument contributes. Free time changes the delay length when Echo time is set to Free.

Routes run in instrument order. Within each instrument, A runs before B, and the destination range bounds their combined result before the next instrument applies its routes. For example, a Replace route on bass setting Delay to 35% followed by a strings route adding 20 percentage points gives a 55% delay return. Bypassing both restores the project’s delay setting.

For Plaits patches, **Destination** includes Decay, LPG color, FM amount, Aux mix and Model alongside Harmonics, Timbre and Morph. FM amount spans −100% to +100%. Aux mix moves between the main and auxiliary outputs. Model selects among the 24 Plaits engines. For a two-model rhythm, use **Step mod**, unipolar, Replace and +100% depth on Model. Set levels to 0% and 100% to alternate the first and last models. A per-note lock holds its parameter on that voice until the next trigger on the same voice. Decay, LPG color, FM amount, Aux mix and Model also appear in both the single-target macro assignment and the named macro binding editor. In a named bank, 50% maps to zero FM with full-range linear endpoints. Swap a model binding’s endpoints to sweep through the engines in reverse order.

**Logistic chaos** glides between successive values of a logistic map. **Gen envelope** rises and falls once per route cycle, with a new attack length, peak and release time each cycle. Both follow the transport and replay from the project seed. For a gain swell, choose Gen envelope, Gain and unipolar polarity. Set Cycle to four beats to get one swell per four quarter notes. For an example, load **Experimental**. Its first instrument changes timbre over two-beat chaos cycles while the fourth instrument’s morph follows a four-beat envelope.

**Note pitch**, **Velocity**, and **Note accent** hold the most recent triggered value on the selected channel. For a brighter attack on harder notes, choose Velocity, Timbre, unipolar polarity, +100% depth and Replace. Enter velocities in **Instrument steps**. Velocity 64 then sets timbre near 50%, while 127 or Auto sets it to 100%. Note pitch spans MIDI 0–127 after harmony and transposition. Accent spans 0–100%. Rests hold the previous value; restarting clears it until the first attack. When a note source drives the Pitch destination, the preceding strike shapes the next pitch. Other destinations respond on the current strike, including ratchets.

**Attack-decay** and **Gate ADSR** restart on every note or ratchet. Select **Modulation → Source**. Use Left or Right to select the envelope. Move Down three rows to **Attack**. Press OK to select a stage and Left or Right to edit it. Attack, decay and release span 0–2550 ms in 10 ms increments. Sustain spans 0–100%. Attack-decay always falls to zero. Gate ADSR holds at sustain until the note ends, then releases from its current level. Free notes use one track interval divided by their ratchet count. Save the project or instrument to keep both routes and their stage settings.

For slowly shifting pan or timbre, choose **Random walk** as the source. Each **Cycle** holds one level, then the walk can step up, step down or hold. Depth sets the size of the movement. Add smoothing for a gradual transition between levels. The project seed, instrument role and route slot determine the path, so transport restart replays it.

**Beat phase** and **Bar phase** rise from the start to the end of a metrical beat or bar. Select 1, 2, 4 or 8 in **Cycle** to stretch the ramp over that many beats or bars. For example, in 3/8, one beat lasts an eighth note and one bar lasts three eighth notes. For a gain swell, select Bar phase, Gain, unipolar, +100% depth and Replace. Pausing holds the position. Restarting begins at the foot of the ramp.

**Clock pulse** sends a high level for the first quarter of each division and a low level for the rest. Three rows below Source, **Clock division** defaults to **Track**, following that instrument’s rate and phase offset. Select a straight, dotted or triplet division to follow the shared transport from the downbeat. The pulses follow swing and go low on pause. To hear them, choose Gain, unipolar, Replace and +100% depth on a sustained sound.

Use **Sequence pos** to move a parameter once per step on the selected track. The first step gives 0% and the last gives 100% with unipolar input. Rests advance the position and ratchets keep their step’s value. Rotation changes the starting step. **Track length**, three rows below Source, edits the same length as the sequence editor. For a repeating pitch climb, use a written phrase of identical notes and route Sequence pos to Pitch with unipolar input, Add and +25% depth. The last step sounds one octave above the first.

For an authored control pattern, choose **Step mod** on either route and press **OK: Steps**. Left and Right select a step. Up and Down change its level by 1%, and the −10 and +10 buttons make larger edits. **Len −** and **Len +** set the length from 1 to 16 steps. Shortening the pattern preserves hidden levels. Press **Done** to return to the route. **Cycle** sets the duration of the whole pattern in quarter notes. Try four levels of 100%, 25%, 75% and 0% on a unipolar Gain route with Replace and +100% depth, then set Cycle to one beat for a sixteenth-note rhythm. Save the project or instrument to keep the pattern.

Choose **Function** and press **OK: Curve** to draw a repeating control curve. Left and Right select a point. Up, Down and the ±10 buttons edit its level. **Len −** and **Len +** set the number of equally spaced points. The curve moves linearly between adjacent levels and returns from the last point to the first over the final segment. Set two points to 0% and 100% for a triangle. Switching between Function and Step mod on the same route keeps your points and cycle length.

### Record a gesture

Choose a voice and **Mod route**, then press OK to open **Gesture loop**. Select **Record** and press OK again. During playback, Left/Right change the value by 5 percentage points, Up/Down by 20. Press OK or **Loop** to hear it repeat. The selected route uses Gesture as its source. Assign **Gesture** as the source on another route to drive a second parameter from the same movement.

For a parameter take, choose **Record edits** on **Gesture loop** and press OK. Up/Down selects any of the 72 registered controls for the current instrument. Left/Right edits the selected control by one of its usual steps. The four value buttons make larger changes. The editor starts on the route destination, so you can choose another input before recording. Edits from the web editor or a mapped external controller also record when addressed to the selected control and channel. Each edit sets the actual parameter and records its position within its range as 0–100%. For example, pan at hard left, center and hard right produces 0%, 50% and 100%. The route destination can be a different parameter, such as timbre. Press **Loop** or OK to play the take. **Overdub edits** replaces only the clock positions you edit. Save the project to keep the loop.

Each loop has sixteen positions. The current route’s **Cycle** sets its duration to 1, 2, 4 or 8 units. Below **Gesture loop**, set **Gesture clock** to **Beats** for quarter notes or **Seconds** for an independent loop. Seconds mode advances through tempo changes, transport pause and rewind while audio is running. Each playback route can stretch or compress the loop with its own Cycle. Use **Overdub** to change positions while keeping the rest, **Reverse** to toggle direction, or **Clear** to erase the shared recording. Switch **Gesture motion** to **Frozen** to hold every gesture route at its own position. Choose **Moving** to rejoin the current clock. Recording or overdubbing releases the hold. Changing an individual route’s enabled state bypasses that destination. Save from the bass editor to restore the loop and its routes on restart.


The control clock defaults to 1,000 Hz. Left and Right select 250, 500, 1,000 or 2,000 Hz independently of the audio buffer size. Save the project to keep the routes and update rate. The **Ambient** factory project demonstrates three routes.

The following controls shape the selected route. **Route enabled** bypasses the slot and keeps its source, target and depth ready for recall. **Polarity** selects a bipolar wave (−1 to +1) or a unipolar wave (0 to 1). **Response** offers Linear, Squared or Square root. Squared reduces movement near the center, and Square root increases it. **Offset** adds a signed percentage of the destination span after depth. An enabled source with depth zero can supply a constant offset. Turning off the route also removes its offset. **Combine** chooses Add, Multiply or Replace. Multiply scales the current value by one plus the shaped percentage. Replace maps 0% to the minimum and 100% to the maximum. Use unipolar input for a full-range replacement sweep. **Route smoothing** sets the time to move across the full destination range. At 1,000 ms a jump spanning one quarter of the range takes 250 ms. Off follows the source immediately. **Route minimum** and **Route maximum** bound this slot’s combined result as percentages of the destination range. The default 0–100% leaves the two slots free to combine before the final destination clamp.





## Set effects for one instrument

Select an instrument with **Voice**. Select **Mixer → Delay send**. Down moves to **Reverb send**. Left and Right adjust the percentage of that instrument’s post-fader stereo signal sent to the shared effect. Set both to zero for a dry instrument. The shared delay also feeds a small amount of its echo into the reverb. Existing tails continue to decay when a send is lowered or an instrument is muted.

Both sends start at 100% to preserve the original ensemble mix. The global Delay and Reverb macro targets adjust the return levels for the whole ensemble. A mixer scene captures both the individual sends and the shared returns.

## Solo instruments during playback

Select **Mixer → Solo**. Right adds the current instrument to the solo group. Use **Voice** to select another instrument and add it the same way. Left removes the selected instrument. Clearing the last solo restores the previous mix. Muted instruments stay muted. An instrument outside the solo group keeps advancing with the ensemble, ready to rejoin in time. Mixer scenes and project saves retain the solo group.

## Capture and recall a mixer scene

Select **Scenes → Capture mix**. Select slot 1–4 with Left or Right. For a custom combination, press **Groups** (Run on the device, B on desktop). Up/Down selects a group. Left excludes it and Right includes it. **Only** selects just the highlighted group and **All** selects every group. Press OK to use the selection, then OK on Capture mix to store the scene. Back discards the pending selection. **Scope** (Edit on the device, V on desktop) cycles forward through combinations of Mutes, Levels, FX, Synth, Harmony, Morph, Generators, Modulation, Macros, Phrases, Transport and Routing. The third soft key (C on desktop) cycles backward. From Full mix, press **Scope −** once to select Generators. It stores all eight generator roles, pattern sources, generator enable flags, Euclidean hits, rotation, register taps, accents, trigger chances, ratchet shifts, freeze flags and mutation counts. A fade switches these settings together at its endpoint. Written notes and track clocks keep playing. Press **Scope −** twice from Full mix to capture **Modulation**. It saves both route slots on all eight instruments, including step shapes and envelopes. When a slot has the same routing configuration in both scenes, a fade or manual blend interpolates its depth and offset. A change of source, destination or routing law switches the whole slot at the endpoint. With Route to mix, the live scene-position controller keeps its slot and the routing matrix follows its position one 24-frame audio block later. Morph stores each instrument’s pattern blend position. To capture **Macros**, press Scope − three times from Full mix. Recall restores both macro positions and the exact values of the destinations they controlled when captured. This includes the selected instrument’s direct assignments and each enabled binding in a named bank. A fade interpolates shared continuous destinations. The Plaits model and the Auto pulse-count setting switch at the endpoint. Macro names and assignment definitions belong to the project. Full mix includes the three mixer groups. Mix+synth adds instrument sounds to the full mix. Press **OK** to capture the displayed scope. Mutes also stores solo, voice membership and the ensemble size. Recalling a six-instrument scene after shrinking the ensemble to two restores all six slots. During playback, newly available instruments can strike on the next downbeat. Retiring one-shots ring out and loops follow their release envelopes. Older scenes keep the live ensemble size. Levels includes pan and master gain, and FX includes channel filters, drive, sends and shared effects. Each slot remembers its own scope. Change a mix setting, go to **Recall mix**, select the slot and press **OK**. The default **Immediate** timing applies the selected groups as soon as you recall the slot. Older projects open with **Full mix** on their saved scenes. Synth captures each channel’s Plaits model, harmonics, timbre, morph, decay, LPG, FM and AUX. A fade interpolates the seven continuous controls and switches the model at its final downbeat. Manual Blend switches the model at the B endpoint. Harmony captures the project key, key-change timing and chord progression, plus each channel’s local key, pitch mode, chord voice, octave range and voice leading. During a fade the harmony switches on the final downbeat. Manual Blend switches it at the B endpoint. Choose **Transport** to capture tempo, swing and time signature. During a fade, tempo and swing change gradually. The meter switches at the final downbeat of the outgoing meter. A manual blend adopts the target meter at 100%. Playback continues on the same sample clock. Select **Phrases** to store all eight instruments’ written notes, expression, sound locks and timing grids. **All** in the group picker includes phrases. The browser’s **Capture groups** menu offers **All groups** and **Written phrases**. When Phrases and Generators are selected together, each instrument keeps its outgoing generator and written notes until its own cycle ends. The generator role, source and variation settings change with the phrase. Recapturing without Phrases clears the slot’s previous phrase attachment. Press **Save** in the bass editor to keep the scenes across restarts.

**Routing** captures each instrument’s MIDI note input, output (internal audio or MIDI channel 1–16) and base CV level. The browser calls this group **MIDI and CV routing**. A fade moves CV continuously and switches MIDI assignments at the endpoint. A held external note releases on its original channel. The next strike uses the new output.

On **Recall mix**, **Last recall** shows the last slot applied in this session. **Queued** shows the slot and its timing until playback reaches the requested boundary. You can browse other slots while it waits.

To duplicate a stored scene, select it on **Recall mix** and press **Copy** (Run on the device, B on desktop). The panel suggests the first empty slot. Use Left/Right to choose another destination, then **OK: Copy** or **OK: Replace**. Back cancels. The destination becomes the selected slot, with the source’s settings and scope. To make a variation, recall the copy, adjust the live mix and capture into that same slot. Save the project from the editor.

To fade between mixes, recall your starting scene, then select the destination on **Recall mix** and press **Blend** (Edit on the device, V on desktop). The current live mix becomes A and the stored slot becomes B. Left/Right moves 5%, Up/Down moves 20%, and the endpoint buttons audition A or B. **Done** or **OK** keeps the current mix. Save the project to keep a halfway mix after restart. The destination’s scope determines which settings move. At B, mute and solo changes wait for the next bar while playing. Moving back toward A restores its mute and solo states on a bar boundary. Delay time mode switches at B. Both stored scenes remain available.

Include **Synth** when capturing a scene to store each instrument’s Plaits settings, sample slot, playback region, direction, amplitude envelope and choke group. Synth also captures transposition in semitones, one or two voices, the voice-stealing policy and same-pitch retrigger behavior. These four settings switch together at the destination of a fade or blend. Transposition affects subsequent strikes. When returning to one voice, the second Plaits voice fades, a secondary sample one-shot finishes and a secondary loop uses its release envelope. When blending between two regions of the same sample, the start and end points move with the blend. A different source, direction or choke group takes effect at the destination. Project bundles include user WAVs referenced only by a saved scene or an active routed blend.

Select **Live → Voice actions**. Browse with Left/Right and press OK to select the instruments. **Remove** stops new strikes and ratchets on those tracks. An audible one-shot finishes, and held notes and sample loops use their release. **Enter** brings the selected instruments back on the next downbeat. With playback stopped, it prepares them for the next start. The group selection and arrangement state are saved with the project. Scenes captured with the **Mutes** group also remember which voices were removed.

Select **Live → Generator actions**. Left/Right browses the active instruments. OK adds or removes the displayed track from **Targets**. **All** selects every active instrument and **Clear** deselects them. The project saves this selection independently of the instrument you are editing.

**Freeze** holds the generators on the selected tracks together. If some are already frozen, they stay frozen. **Thaw** releases the group. **Regen** advances the variation on each selected, unfrozen generator that supports mutation. Written notes stay editable and intact. The transport and other instruments keep playing.

Select **Live → Arrange**. While the ensemble plays, Left/Right selects which action to configure. **OK: Assign** cycles its destination through mixes 1–4 and Unassigned. Prepare the mix slots in Scenes. For example, capture a sparse verse in mix 2 and assign **Breakdown** to mix 2.

The four performance keys on this row trigger **Build**, **Breakdown** (shown as **Break**), **Fill** and **Drop** directly. On desktop they are **X**, **C**, **V** and **B**. Each uses the current scene recall timing and scope. A valid action interrupts a running chain. The recalled mix stays active until the next transition, so you can play a Fill followed by a Drop at the moment you choose.

Select **Live → Reference scene**. Left/Right assigns a mix slot or clears the assignment. Press **OK: Return** to interrupt a running chain and recall that mix using the current recall timing. The row shows the last recall and any queued recall. The assignment is saved with the project. You can browse other mixes in Scenes without changing the reference.

If the destination has stored written phrases, **B 100%** cues them for each instrument’s next cycle. Moving below 100% cues the phrases that were playing when Blend opened. Turning back before an instrument switches lets it keep its current phrase and any live edits. **Done** keeps the phrases already sounding and cancels switches still waiting for a boundary.

In **Routed Scene**, the modulation output selects the phrase. At 100% each track queues B. Below 100% it queues A. Press OK while the route is active to save both endpoints, the side each track has reached, and edits to the playing phrases. Reopening the project lets you keep performing the same blend.


Select **Scenes → Recall timing**. Choose **Next beat**, **Next bar**, **Pattern end**, or **After bars**, then return to **Recall mix** and press **OK**. Beat and bar follow the current meter. **Pattern end** uses the voice selected when you press **OK**. Its next cycle starts after its own step count, clock division and phase offset. Switching voices while waiting keeps the original reference. You can keep editing the phrase while waiting. Requesting another scene replaces the queued one. A paused transport holds the request until playback reaches a boundary. Project saves keep the timing preference and the last applied mix.

For a multibar transition, set **Recall timing** to **After bars**, then press **Down** to **Recall bars**. Choose 1–64. A value of 3 applies the mix on the third upcoming bar line. When queued before playback starts, the mix changes at the start of bar 4. The count follows transport through pauses and tempo changes. The project saves your bar-count setting.

For a gradual transition, choose **Bar fade** under **Recall timing** and set **Recall bars** to 1–64. Select the destination on **Recall mix** and press **OK**. The fade starts on the next downbeat, follows the transport tempo, and holds its position while paused. **Queued** shows the percentage. Press **OK: Hold** on the same slot to keep a partial mix, or select another scene to retarget. Save from the editor to retain the mix. The target’s mute, solo and delay-mode changes take effect on the finishing downbeat.


### Play and edit a scene chain

Select **Scenes → Recall bars** and press **Chain** (Edit on the device, V on desktop). Detroit Techno includes a chain that plays Build for two bars, Peak for four, fades to Breakdown over two bars, holds for two and returns to Peak for two. Press **Start**. The first entry starts on the next downbeat. When the chain ends the ensemble keeps playing its last mix.

With the chain stopped, Up/Down selects a field and Left/Right edits it. **Add** inserts after the selected step and **Remove** deletes it. Each of up to 16 steps references one of the four stored scenes. Set **Fade bars** to zero for a cut, or 1–64 for a fade. From **Chain step**, press Up twice for **Fade curve**. **Linear** moves at a constant rate. **Ease in** starts slowly and **Ease out** starts quickly. Halfway through a fade they reach 50%, 25% and 75% of the change respectively. Each curve reaches the target on the same downbeat. **Hold bars** runs after the transition. **Repeats** counts how many hold periods elapse before checking **Advance** probability. A missed check holds the mix for one more period. **Next** proceeds through the list, **Restart** jumps to its first step, and **Stop** ends it. The project seed reproduces probability choices.

To attach the current written phrases to a stored mix, select its chain step, press Up from **Chain step** to **Written patterns**, then press **Store** (Edit/V). Left clears the attachment. Save from the instrument editor. When the chain enters that mix, each playing track finishes its own cycle before adopting the stored notes, expression, parameter locks and timing grid. The transport keeps running. Copying the mix from the panel or web editor also copies its phrases. With the transport stopped, choose **Immediate** and recall the mix to load its phrases for editing. During playback, individual recalls also load the stored phrases. Choose **Next beat**, for example, to recall the mix on a beat and let each instrument change phrase at its next cycle boundary. For a bar fade, phrase switching starts when the fade reaches its target. You can edit a switched track while a longer loop finishes. Choosing another scene replaces any phrase switches still waiting. Capturing a new mix in the same slot clears its old phrases.

During playback, Left/Right selects a step for manual recall. **Recall** (Edit/V) interrupts the chain and recalls the selected mix immediately. Any stored phrases switch on their respective track boundaries. This shortcut preserves the project’s usual recall timing. **Stop** or **Done** keeps the sounding mix. Save from the instrument editor to keep the chain and mix across restarts. To render a saved arrangement, run `target/release/holding-pattern --render-chain factory/detroit-techno.json detroit-chain.wav 25`.

## Shape the selected Plaits voice

Select **Instrument → FM amount**. Down then selects **Decay**, **LPG color**, and **Aux mix**. Left and Right adjust the highlighted value during playback.

- **FM amount** controls how strongly the Plaits trigger envelope bends pitch. Negative values reverse the bend.
- **Decay** sets the envelope decay. **LPG color** changes the response of the low-pass gate. Their effect depends on the synthesis model.
- **Aux mix** crossfades between the model’s main output at 0% and auxiliary output at 100%.

Both project saves and standalone sound presets retain these controls. To render a saved project with the same engine, use `target/release/holding-pattern --render-project PROJECT.json NEW.wav 16 3576`. The output is a new 48 kHz stereo PCM file. Rendering uses the saved transport state.

## Write a part for any instrument

Choose the instrument with **Voice**. Select **Sequence → Instrument pattern** and press **OK** to edit. Left and Right move through the instrument’s loop. Up and Down enter or change a pitch. **Note/rest** or **OK** toggles the selected step. The first edit starts the written part. **Model −/+** changes that instrument’s Plaits sound. **Save** stores the entire ensemble.

On the **Instrument pattern** row, Left selects the generator and Right selects the written part. Switching retains the notes, including steps beyond the current loop length. Non-bass editors also expose the switch on their first soft key. The original bass shortcut and bass phrase tools remain available.

## Add accents, repeats and sound changes to a part

Choose the instrument with **Voice**. Select **Sequence → Instrument steps**. Left and Right select Accent, Chance, Ratchets, Harmonics lock, Timbre lock, Morph lock, Decay lock, LPG lock, Aux lock, FM lock, Model lock, Timing, Duration, Velocity or Gate. Press **OK** to edit that lane. Left and Right now select a step, and Up and Down change its value. The two middle value buttons make larger changes to percentages. Ratchets range from one to four hits within the step. For a lock, **OK** copies the instrument’s current control value to that step. Press **OK** again to release it. Use **Back** to choose another lane and **Save** to store the ensemble.

For example, choose **Model lock**, select a step, press **OK** to copy its instrument’s model, then press Up to hear the next model on that step. Model locks span all 24 Plaits models. **FM lock** sets pitch-envelope depth from −100% to +100%. **Decay**, **LPG** and **Aux** set decay, low-pass gate color and the main/aux output blend from 0% to 100%. Press **OK** on a set lock to release it. Each repeat of a note uses its step’s lock settings.

**Timing** moves a note earlier (negative) or later (positive). From **Accent**, press Left four times to **Timing**, then **OK**. Use Up/Down for one pulse or −10/+10 for ten. A quarter note has 96 pulses. At 120 BPM with straight timing, six pulses span 31.25 ms. Swing stretches or shortens the pulses on each side of the beat. Zero keeps the note on the grid. The panel stores up to ±12 pulses and shows the playable offset when a fast grid limits it (±10 on sixteenths, ±2 on thirty-second-note triplets). An early first note at transport start plays on the downbeat. **Phrase range → Timing** moves sounding notes in a selection together.

**Duration** sets the length of a note in the selected instrument’s own steps. From **Accent**, press Left three times to **Duration**, then **OK**. Choose 1–128 steps, or **Auto** to keep the patch and gate behavior. For example, on a sixteenth-note grid, enter a note followed by three rests, choose **4 steps**, and leave **Gate** at **Free**. The note stays held for a quarter note. A two-voice instrument can start another pitch while the first is held. Reusing a voice starts the new note. **Phrase range → Duration** lengthens or shortens each selected sounding note by one step.

**Velocity** sets how hard a note strikes the selected Plaits model. From **Accent**, press Left twice to **Velocity**, then **OK**. Down from **Auto** starts at 127. Use Up/Down for single units and −10/+10 for larger changes. Zero silences the hit. Auto uses the patch’s original attack. Each ratchet uses the step’s velocity. To change the level after synthesis, use **Accent**. To adjust several notes, choose **Velocity** under **Phrase range** and apply Up or Down to the selection.

**Gate** controls how long a hit sounds. From Accent, press Left once to select Gate, then OK. **Free** uses the patch’s natural decay with Auto duration and holds for the full length with an explicit duration. Set 1–100% to release the voice after that fraction of the note length. Ratchets keep their attacks inside the original step and divide the sounding length equally among the repeats. At 120 BPM, a 50% gate on a straight sixteenth lasts 62.5 ms, or about 20.8 ms per hit with three ratchets. Existing delay and reverb tails continue after release.

Each instrument’s repeats follow its own step duration and swing. A probability decision applies to the whole group of repeats. Freeze repeats the same cycle’s probability decisions. The existing **Bass steps** shortcut opens these controls directly for channel 3.

## Change the ensemble size

Select **Project / settings → Channels**. Left and Right set the active count from 1 to 8. Press **Voice** to cycle through the active instruments. Channels 5–8 start as Lead, Pad, Percussion and Keys. Each has its own Plaits sound, generated sequence, timing, mix and modulation. Shortening the ensemble fades the removed channels and keeps their settings for the next time you expand it. Use the bass editor’s **Save** to store the ensemble size. Projects from earlier releases open with four active channels.

## Name an instrument

Select an instrument with **Voice**. Select **Instrument → Instrument name**. Press **OK**, use Left and Right to select a character and Up and Down to change it, then press **OK** to finish. Names can contain up to 16 characters. The performance panel and macro mapping selector show the new name. Save the project to keep it. Older projects start with Kick, Hats, Bass and Strings.

## Give notes overlapping tails

Select an instrument with **Voice**. Select **Instrument → Polyphony** and adjust it to two Plaits voices. One voice retriggers on every note. With two, the default allocation alternates voices so the previous note can decay.

The next two rows control how the two voices share notes. **Repeat pitch → Reuse voice** sends a repeated pitch back to its assigned voice, leaving the other tail playing. **Steal voice** chooses which voice a new pitch replaces once both have played. Choose **Highest pitch** to keep a low drone, **Lowest pitch** to keep a high note, or **Oldest** for playing-order priority. Save the project to retain each instrument’s choices.

For a repeatable performance test, run `target/release/holding-pattern --bench-voices 8 3576` to render the demo with one through sixteen voices. Use `target/release/holding-pattern --play-voices 8 8 3576` for eight seconds of eight-voice playback through the host audio device.

## Reuse a sound

Select a voice on the performance panel. Select **Instrument → Sound presets** and press **OK**. Left and Right browse 16 user slots and nine factory patches. **Load** applies the selected sound to the current voice. **Vary** changes harmonics, timbre and morph by up to 15 points each. **Name** opens the 16-character editor. Left/Right selects a character, Up/Down changes it, and OK finishes. **Save** writes the live patch and its name into an empty user slot. For an occupied slot, the panel shows **Replace slot?** with the stored name. Press **OK** to replace it. Holding **Save** keeps the stored patch intact. Back or another action cancels the replacement. Save to a second slot to duplicate it. Saving a sound is independent of saving a project.

Transfer a sound between installations with the release binary built by `scripts/cargo-local build --release --locked`. Slot numbers are 1–16. Import validates the file before replacing that slot.

```sh
target/release/holding-pattern --export-sound 1 bass.json
target/release/holding-pattern --import-sound 3 bass.json
```

## Render and measure

```sh
mkdir -p out
scripts/cargo-local build --locked --release
target/release/holding-pattern --render out/ensemble.wav 16 3576
target/release/holding-pattern --bench 30 3576
/usr/bin/time -f 'user=%U sys=%S cpu=%P rss_kb=%M' target/release/holding-pattern --play 10 3576
```

See [development setup and deployment](Development.md), [architecture](Architecture.md), [verification and benchmarks](Verification.md), [pinned upstream inventory](Upstreams.md), and [license and attribution](Attribution.md).

### Audition a WAV on the panel

Run `target/release/holding-pattern --import-sample 1 drums.wav` under the same account as the panel. Add `--normalize` to bring the loudest sample to full scale. Slots 1–16 accept mono or stereo PCM and float WAVs at 8–192 kHz, up to 60 seconds. A successful import replaces the selected slot. The app keeps its stereo 48 kHz copy under `$XDG_DATA_HOME/pulse-garden/samples` (default `~/.local/share/pulse-garden/samples`).

Select **Instrument → Sample preview**. Select a slot with Left or Right and press OK to play it from the beginning. Preview plays through the monitor at half gain, including when the transport is paused. A live master recording captures the ensemble separately from the audition.

Four factory sounds follow slot 16. From slot 1, press Left once for Zap, twice for Closed hat, three times for Snare or four times for Kick. Press OK to audition the selected sound.

### Play a sample from a pattern

Select **Instrument → Channel sound**. Use Voice to select an instrument. Left and Right switch its sound among Plaits, the 16 imported slots, and the four factory samples. The channel keeps its sequence, gain, pan and effects sends. Open the editor with OK and use Save to recall the assignment at startup.

C4 (MIDI 60) plays a sample at its recorded rate. C5 plays it an octave higher in half the time. The channel’s voice count selects monophonic or two-voice playback. Accents, velocity, gates, ratchets and voice stealing also apply to sample notes. Project bundles transfer the required user WAVs and remap their slots on import. Standalone instrument and sound JSON files refer to a user sample by its local slot number. The running sequencer retains decoded slots in memory. Relaunch after replacing a slot that it has already played.

The sampled pattern editor shows **Slot −** and **Slot +**. These cycle the sample without changing the notes. Phrase Undo and Redo restore these slot edits along with the phrase. Sound presets retain the sample assignment and transpose. Vary shifts a sampled patch by up to seven semitones within the instrument's transpose range.

### Trim, loop or reverse a sample

Select the instrument with **Voice**. In **Instrument**, select **Sample start**, **Sample end** or **Sample playback**. Left and Right adjust the trim in one-percent steps or choose Forward, Reverse, Loop or Reverse loop. Press OK on any of these rows to open that instrument’s pattern, then Save to keep its settings.

Each new note picks up the current region. Forward starts at the first selected frame and Reverse starts at the last. The loop modes repeat the same region at the note’s pitch until its gate ends, the playhead is replaced, or the transport stops. A free gate can sustain a loop across rests. The source WAV stays available at its full length for other instruments.

### Choke an open hat with a closed hat

Choose the open-hat instrument and select **Instrument → Choke group**. Choose **Group 1**. Use **Voice** to select the closed-hat channel and assign it to the same group. When the closed hat plays, the open hat’s playheads stop with a one-millisecond fade. Set **Off** to let the samples overlap again.

There are eight independent groups. A hit also chokes earlier notes on its own channel. If several channels in one group trigger in the same audio block, the highest-numbered audible channel with an available sample wins. Mute and solo apply before this choice. Save the project to keep the assignments.

### Shape the amplitude of sample notes

From **Choke group**, press Up to reach **Sample release**, **Sample sustain**, **Sample decay** and **Sample attack**, in that order. Attack, decay and release range from 0 to 2,550 ms in 10 ms steps. Sustain ranges from 0 to 100%. Try 100 ms attack, 100 ms decay, 50% sustain and 200 ms release on a loop. Set a gate or note duration so the loop reaches its release stage.

Each strike takes its own copy of the four settings. If the gate closes during the attack, release fades from the level the note has reached. One-shots also fade at the end of their selected region. Choke groups still cut off a sounding sample in 1 ms. Open the instrument editor with OK and press Save to keep the settings.

### Render a sound into a sample slot

Select **Project / settings → Render sample**. Select the instrument with **Voice** and use Left or Right to choose Note, Phrase or Loop. Note plays the selected pitch for one beat and includes one second for the release. Phrase captures one cycle of the selected instrument from its first grid position. Loop captures one bar of the ensemble with the current mute and solo settings.

The next three rows select wet or dry effects, note pitch and destination. **Next free** preserves existing clips, as does choosing an explicit empty slot. Press OK on any render row and continue editing while it runs. The completed slot becomes the **Sample preview** selection. To sequence it, choose the slot under **Channel sound**, open the instrument editor and Save.

The command-line equivalent for a wet phrase on channel 1 saved to slot 3 is `target/release/holding-pattern --render-sample project.json 1 3 phrase wet`. All three modes write stereo float WAVs at 48 kHz.

To substitute a rendered phrase for its Plaits voices, save a copy of the original instrument or project. Render **Phrase** with **Dry** if you want to keep using live effects. Assign the rendered slot to the channel and use **Forward** playback. Keep the original step rate and length, then place one C4 (MIDI 60) at the start with rests until the next cycle. Use zero transpose and a full-length sample region. Adjust the channel gain by ear because the render already includes the original instrument and master levels. Changing the song tempo after rendering changes when the clip retriggers. The recorded audio still plays at its sampled speed.

### Import a local WAV from the panel

Place WAVs directly in `~/Files`, or use a take from the panel’s master recorder. Select **Project / settings → Import WAV** and use Left or Right to choose a filename. The next row toggles **Normalize WAV**. Press OK on either row to import. Import uses the same **Destination** setting as rendering and protects occupied slots. Leave both import rows and return to scan for newly added files.

### Transfer a project with its samples

From **Project / settings**, select **Export project** and press **OK**. The panel writes the current ensemble, including live edits and referenced user samples, to a named `.pgbundle` directory under `~/Files/`. Repeated exports get numbered names.

To import, place a project bundle directory in `~/Files/`. Select **Import project**, use Left/Right to choose the bundle, then press **OK**. Playback continues while the panel copies it to the first empty **My projects** slot. The panel displays the slot number. Open **Ensemble → My projects**, select that slot and press **Load** to play it. If the panel reports invalid project JSON, retrieve a fresh copy of the bundle. For a version error, use a bundle saved in the displayed version range. You can select another bundle and retry during playback. If you add a bundle while browsing, leave the import row and return to refresh the list.

With the panel closed, export to a new directory ending in `.pgbundle`. Copy that whole directory to the other installation and import it. Import selects the project for the next panel launch.

```sh
target/release/holding-pattern --export-project beat.pgbundle
target/release/holding-pattern --import-project beat.pgbundle
```

The bundle holds `project.json` and a `samples/` directory for referenced user WAVs, including sounds on inactive channels. Factory sounds travel by their built-in IDs. Import reuses byte-identical samples and assigns a free local slot when a different sample occupies the original number. You can also render directly from a copied bundle with `--render-project beat.pgbundle beat.wav 8`.

### Share one instrument or sound with its sample

On the panel, open **Instrument → Import sound**. Left/Right chooses a sound bundle in `~/Files`. Press **OK** to import it into the first free user preset slot. The status shows which slot to load under **Sound presets**. To share a saved patch, open **Instrument → Export sound**, choose its user slot with Left/Right, and press **OK**. Each export creates a new named `.pgbundle` in `~/Files` and includes the patch’s user sample, if any. Both transfers run while the ensemble plays.

Use the library slot number for the instrument or sound you want to export. For example, these commands export instrument 1 and sound preset 3. Copy the resulting directories to the receiving installation, then import into the desired library slots.

```sh
target/release/holding-pattern --export-instrument 1 keys.pgbundle
target/release/holding-pattern --export-sound 3 pluck.pgbundle
target/release/holding-pattern --import-instrument 5 keys.pgbundle
target/release/holding-pattern --import-sound 2 pluck.pgbundle
```

Load instrument 5 from the panel’s instrument library or sound 2 from **Sound presets**. The instrument carries its phrase and local macro bindings. The preset carries its patch, trim and amplitude envelope. Both reuse a matching local WAV and preserve other samples when slot numbers differ. Plain JSON remains available for sharing definitions against an existing sample library.

## OSC input

Set `PULSE_GARDEN_OSC_LISTEN=127.0.0.1:9000` when launching the panel to receive OSC from software on the same computer. For a persistent setting on desktop or Flipper OS, put the address and UDP port on one line in `osc-listen.txt` in the Holding Pattern application data directory and restart the app. Use the device’s LAN address to receive from another computer. The environment setting takes precedence. With neither setting the OSC input is off. Any sender able to reach the configured port can edit the playing project.

Send one OSC message per UDP datagram to `/pulse-garden/CHANNEL/PARAMETER`. Channels are numbered 1–8. Use a stable registry ID and one integer or float argument in its native unit. Floats round to the nearest integer and the registry enforces each control’s limits. Shared parameters such as tempo work with any channel number. Run `target/release/holding-pattern --list-parameters` for the full ID and range table. Add `--json` to export all parameter descriptors, including native units, channel defaults and supported control paths. [Parameter catalog](Project-format.md#parameter-catalog)

To use a controller’s own address, open **Project / settings → OSC mappings**, press OK, then **Add**. Move the OSC control once. The panel learns its address and applies that first value. Up/Down selects the input limits, destination instrument, parameter and output limits. Left/Right changes the selected field. On **Learn address**, Left/Right arms or cancels learning. **Fine** changes input adjustments from 1 to 0.01. Press **Save** to keep the assignments in this project.

In the browser, choose **OSC address mappings** to enter an address directly. For example, map `/desk/fader` with input 0–1 to instrument 3 pan at −100 to +100. A value of 0.75 pans right to +50. Reverse the output limits to invert the fader, or assign the same address to several instruments. **Apply mappings** makes the edits live. The panel’s Save action persists them.

With liblo’s `oscsend`, these two messages set tempo to 132 BPM and pan instrument three left. After closing the sender, the panel can continue editing and save the same project.

```sh
oscsend 127.0.0.1 9000 /pulse-garden/1/transport.tempo i 132
oscsend 127.0.0.1 9000 /pulse-garden/3/voice.pan f -30.0
```

## Simulated GPIO input

In the app data directory, put `127.0.0.1:9002` in `gpio-listen.txt` and restart the panel. The desktop environment override is `PULSE_GARDEN_GPIO_LISTEN`. In the web editor choose **GPIO input mappings**, add a mapping, select a line, instrument and parameter, set its low and high values, and apply. The mappings travel with the project. Lines 1–8 are simulator channels. Use the diagnostics view to check the listening address and packet counts.

```sh
target/release/holding-pattern --simulate-gpio 127.0.0.1:9002 3 high
target/release/holding-pattern --simulate-gpio 127.0.0.1:9002 3 low
```

The simulator accepts the compact and frame-stamped digital gate datagrams documented for CV/gate on a separate UDP socket. It records the sender frame in diagnostics and applies the level on the next input poll.

In **GPIO input mappings → Transport edges**, select a line and set its rising and falling actions independently. **Start** restarts the sequence, **Stop** pauses it, and **Continue** resumes from its current position. Choose **Off** for an unused edge. You can stage changes for several lines before selecting **Apply transport edges**. Each line starts low when the receiver opens. A repeated level leaves transport alone. A digital level can also drive the existing parameter mappings on the same line.

Transport edges follow the order in which the socket receives the datagrams. While audio is available, the receiver lets the audio callback observe one transport command before taking the next. The **External inputs** diagnostics show the command count and last command.

Under **GPIO input mappings → Scene recall**, choose a line, assign a scene slot to its rising or falling edge, and apply. Each edge recalls its slot once, using the same scene action as a panel button. The scene follows the project’s recall timing, including the selected instrument’s boundary for **Pattern**. An empty slot leaves the ensemble as it was. An occupied slot takes over from a running scene chain. On a shared edge, the receiver applies parameter mappings first, then transport, then scene recall. A quantized recall needs an available audio clock.

## Simulated GPIO outputs

Set `gpio-out.txt` in the app data directory to the receiver’s UDP address (for example `127.0.0.1:9002`) and restart the panel. On desktop, `PULSE_GARDEN_GPIO_OUT` overrides the file. Choose **GPIO output lines** in the web editor. Assign each line to an instrument’s held gate, an instrument trigger, transport running, or clock pulses at the selected pulses per quarter note. Apply the assignments while playing. The project remembers them on save or autosave. Each line defaults to Off.

Gate follows the instrument’s scheduled gate. Trigger and clock pulses last 1 ms at 48 kHz. Transport stays high while running. Each level change uses the frame-stamped digital gate packet understood by the GPIO input simulator. The worker drains queued changes and releases held lines on orderly exit. Playback diagnostics shows sent, dropped and failed packet counts. Simulation measures audio-frame timing. Receiver delivery also depends on the host and UDP connection.

## Simulated CV and gate inputs

Load **Experimental** to try the software adapter. CV 1 sweeps tempo from 100 to 180 BPM and instrument four’s pan from left to right over 0–5 volts. Gate 1 mutes instrument one while high and unmutes it when low. To launch a desktop listener and send a mid-range voltage and a gate pulse, use two terminals.

```sh
PULSE_GARDEN_CV_LISTEN=127.0.0.1:9001 ./scripts/run-desktop
```

```sh
target/release/holding-pattern --simulate-cv 127.0.0.1:9001 1 2.5
target/release/holding-pattern --simulate-gate 127.0.0.1:9001 1 high
target/release/holding-pattern --simulate-gate 127.0.0.1:9001 1 low
```

On Flipper OS put the numeric listen address and UDP port in `cv-listen.txt` in the Holding Pattern data directory and relaunch. Pick the device’s LAN address to receive simulations from another computer. The adapter is off by default. Each message represents a level and lands at the next panel poll. Any sender able to reach the port can supply levels.

To connect two running ensembles, point the sender’s continuous CV or held-gate output at the receiver’s CV/gate listen address. Use the same port number in the sender’s output assignment and the receiver’s input mapping. For example, send pan from −100…100 as 0…5000 mV on port 1 to the Experimental ensemble. Its tempo follows 100…180 BPM while its fourth instrument follows the sender’s pan. A held gate on port 1 independently mutes and releases Experimental’s kick. Diagnostics show the originating audio-frame number of the last accepted timestamped level. During playback the first timestamp from each UDP sender establishes its own frame origin. The receiver applies later levels at the first 24-frame DSP block boundary on or after their deadline. Send events ahead of time to preserve short gates and voltage changes inside a network burst. Simultaneous changes retain their receive order. A new frame zero clears that sender’s pending sequence. Late events run on the next block if their sender frame still follows the last applied change. The compact manual format sets a level on the next available block. With audio unavailable, mappings remain editable and incoming levels apply directly to the panel. The CV/gate listener accepts voltage and gate packets. Combined pitch/trigger and clock packets delivered to the same listener count as rejected datagrams.

Select **Project / settings → Control rate** and press **Inputs** (Edit on device, V on desktop). **Add** inserts a mapping after the current one. Up/Down chooses the field and Left/Right changes it. Choose CV or Gate, input number, instrument, parameter, and the outputs for low and high. Selecting another parameter resets its endpoints to the full native range. CV also has low and high calibration points in millivolts. **Fine** switches voltage edits from 100 mV to 1 mV and output edits to one native unit. **Remove** deletes the selected mapping. Changes affect the next incoming level. Press **Save** to store them in the project.

To modulate an instrument during playback, select its modulation slot and choose **CV input** or **Gate input** on the **Source** row. Set **Input number** to 1–8, then choose the destination and depth. Bipolar CV spans −5 to +5 V. Unipolar CV spans 0 to +5 V. Gates switch between the route’s low and high endpoints. These sources use the same curve, slew, limits, and combine settings as other modulation sources. Save the project to keep the route. On launch, inputs start at 0 V and gate low.

For file-based routing, edit the top-level `input_mappings` array in exported project JSON and import it again. The Experimental factory file includes three working examples. Each mapping specifies input 1–8, instrument channel 1–8, a stable parameter ID, and two output values in the parameter’s native units. CV mappings use two increasing calibration points in millivolts. Input beyond either point clamps to the endpoint. Swap the output values to invert a response. Gate mappings use the first output for low and the second for high. Up to 64 mappings apply in listed order, allowing one signal to drive several destinations.

## MIDI controller input

Run `target/release/holding-pattern --list-midi` to see the ALSA sequencer ports. Put an exact input port name in `~/.local/share/pulse-garden/midi-in.txt`, or put `virtual` there to create a port named **Holding Pattern controls** for a software sequencer. Restart the panel after selecting the port. For a single launch, set `PULSE_GARDEN_MIDI_IN` instead. The browser diagnostics show the connected port, received control count, queue drops and any connection error.

For Flipper OS 2517 emulator testing, enable the guest ALSA sequencer before launching the panel. [Emulator MIDI setup](Development.md#midi-in-the-flipper-os-emulator)

To play an internal instrument from a MIDI keyboard, select the instrument and open **Instrument → MIDI note input**. Choose the keyboard’s channel (1–16). Zero disables incoming notes. Several instruments can listen to the same channel. The keys use each instrument’s current Plaits sound or sample, velocity, mixer settings and voice allocation. They also play with the sequencer stopped. On a dual-voice instrument two different pitches can overlap and release independently. A zero-velocity Note On releases the same key as Note Off. Save the project to keep the input assignment after restart.

The selected MIDI input also accepts Start, Stop and Continue. Start returns the ensemble to beat one, Stop holds its current position, and Continue resumes there. These messages use the current transport clock and work without a channel mapping. Playback diagnostics count transport commands separately from channel controls.

On the panel, choose **Project / settings → MIDI mappings → OK: Edit**. Press **Add** for a new mapping on the selected instrument. Up/Down selects the field. Left/Right changes the message type, MIDI channel, CC number, instrument, parameter, or output endpoints. Pitch bend skips the CC number. **Fine** adjusts endpoints by one native unit. **Remove** deletes the selected mapping and **Save** keeps the current list. A connected controller uses your edits immediately.

In the browser, select **MIDI controller mappings → Add mapping**. Choose a message type, MIDI channel, destination instrument, parameter and output range. Select **Apply mappings** to hear controller changes during playback. You can also add `midi_mappings` at the top level of an exported project and import it. This example lets a controller on MIDI channel 16 pan instrument 4 from right to left using CC74. Pitch bend on MIDI channel 2 transposes instrument 3 by up to two octaves.

```json
"midi_mappings": [
  {"channel":16,"control":{"cc":74},"instrument":4,"parameter":"voice.pan","output":[100,-100]},
  {"channel":2,"control":"pitch_bend","instrument":3,"parameter":"voice.transpose","output":[-24,24]}
]
```

Mappings use native parameter units and apply in list order, so one control can adjust multiple parameters. The panel’s Save action retains mappings and current parameter values across restarts.

## Incoming MIDI clock

Set `PULSE_GARDEN_MIDI_CLOCK_IN=virtual` before launching, or put `virtual` in `midi-clock-in.txt` in the app data directory. Connect your sequencer's clock output to **Holding Pattern clock in**. To subscribe directly to a device, use its exact input name from `--list-midi`. Configure one timing source per instance. Setting both the CV and MIDI clock inputs produces a setup error in the browser diagnostics.

With panel playback running, the ensemble follows 24 MIDI timing clocks per quarter. Start aligns the next tick with the downbeat, a source stall holds musical position, and a tempo change follows the incoming timestamps. Local swing still delays alternate sixteenths. The panel header shows “Waiting for clock” until acquisition and “Ext” with the measured BPM during playback. The tempo editor retains the project’s internal tempo. Playback diagnostics also show the port and received clock count. Use the separate MIDI controls input for remote Play, Stop and Continue. Physical MIDI connections require an available ALSA sequencer device.

## External MIDI instruments

In the Instrument view, select **Output** and choose **MIDI 1** through **MIDI 16** to play an external synthesizer. **Internal** selects the instrument’s saved Plaits or sample sound. Each instrument keeps its routing in project saves and instrument slots. The web editor exposes the same choice as `voice.output`.

Set `PULSE_GARDEN_MIDI_OUT` to the exact destination from `--list-midi`, or put its name in `midi-out.txt` in the app data directory. Use `virtual` to connect another application to **Holding Pattern clock**. The port carries both transport and instrument notes. Each instrument sends its sequenced pitch, velocity, ratchets and gate releases. Auto velocity follows accent. Mute, solo, Stop and routing edits release held notes. Offline stereo rendering includes the internal instruments. To hear externally routed parts, monitor the connected synthesizer.

## MIDI clock and transport output

To synchronize a drum machine or external sequencer, run `target/release/holding-pattern --list-midi`. Put the exact destination port name in `~/.local/share/pulse-garden/midi-out.txt` and relaunch the panel. Alternatively, set `PULSE_GARDEN_MIDI_OUT` for one launch. Use `virtual` to expose a subscribable **Holding Pattern clock** output. After connecting a subscriber during playback, use **Restart** to establish its downbeat.

The output sends 24 MIDI clocks per quarter. Internal swing shifts the played notes while the outgoing clock stays even. Pause sends Stop and silences clocks. Resuming sends Continue, and restarting sends Start. When opening a saved song mid-phrase, the output joins at the next sixteenth with a Song Position Pointer and Continue. Closing playback sends Stop. The browser playback diagnostics show the output port, successful clocks, queue drops and send errors.

## Simulated clock output

To clock an external simulator from the sequencer, put a UDP destination, adapter port (1–8), and pulses per quarter note on one line in `cv-clock-out.txt` in the Holding Pattern data directory. For example, `127.0.0.1:9010 3 24` sends 24 clock edges per quarter on port 3. Restart the panel to use the setting. For a single launch set `PULSE_GARDEN_CV_CLOCK_OUT` to the same string. With both settings absent the output stays off.

Each 18-byte UDP datagram contains ASCII `C`, one byte for the adapter port, an unsigned 64-bit audio frame number at 48 kHz, and an unsigned 64-bit transport pulse at 96 pulses per quarter. Both integers are big-endian. The frame number starts at zero for each audio stream and advances during pauses. Pulse edges follow the sequencer’s tempo and swing, stop during transport pause, and start a new count on rewind. Supported output resolutions are the positive divisors of 96. Use the frame timestamps for timing. UDP arrival time includes audio buffering and delivery jitter. The browser’s playback diagnostics show the active destination and counts of sent packets, full-queue drops and send errors.

Choose **Controls → Clock output routing** in the browser to use **Adapter defaults**, turn the project clock **Off**, or select **This project** and set a port and pulses per quarter. **Apply clock routing** takes effect on the running transport. The next transmitted edge is the next matching transport pulse. **Off** silences the external clock while the ensemble keeps playing.

On the panel, open **Control rate → OK: Outputs**. Use Up/Down to reach **Clock source**, Left/Right to select **This project**, then Down to edit **Clock port** and **Pulses / quarter**. Press **Save** to retain the routing after restart. Moving a project to another host preserves its port and resolution. The receiving host supplies the UDP destination in its own adapter configuration.

## Ableton Link

Select **Project / settings → Ableton Link**. Press **Right** for **On at launch** or **Left** for **Off at launch**, then close and relaunch Holding Pattern. You can change this preference while the ensemble plays. It applies across projects. If another external clock input is configured, disable that input before enabling Link.

The panel stores the preference as `on` or `off` in `ableton-link.txt` in the app data directory. For a single desktop launch, `PULSE_GARDEN_LINK=on scripts/run-desktop 1` overrides the file. The row shows the saved preference and reports an active environment override when you edit it.

Enable Link on another participant on the same local network. Holding Pattern adopts the session tempo when joining. The transport header shows the external tempo and the browser’s playback diagnostics show the peer count and fractional BPM. Edit Tempo on the panel or in the browser to change the session tempo. Starting playback with peers present aligns beat one to the next shared bar boundary using the project's meter. Stopping the local sequencer leaves the other participants playing. If the last peer leaves, local playback continues at the session tempo.

## Simulated GPIO clock input

To clock a receiving ensemble from digital line 3 at 24 pulses per quarter note (PPQN), put `127.0.0.1:9011 3 24` in its `gpio-clock-in.txt` and restart. On desktop, `PULSE_GARDEN_GPIO_CLOCK_IN` overrides the file. On the sender, set `gpio-out.txt` to `127.0.0.1:9011` and assign line 3 to **Clock · 24 PPQN** under **GPIO output lines**. Use the same resolution at both ends. Available resolutions are the positive divisors of 96. Give the clock receiver its own UDP socket if you also use parameter or scene inputs.

The first timestamped rising edge establishes pulse zero. The follower advances between pairs of edges and holds when the source stops. A new high at sender frame zero starts a fresh clock sequence after the sender restarts. Falling edges rearm the input. Repeated levels do not create ticks. Playback diagnostics shows the line, PPQN, inferred tempo, and counts for accepted rising edges, rejected packets and queue drops. Enable one external clock source at a time across GPIO, CV and MIDI.

## Simulated clock input

To clock one ensemble from another, start the receiver with `PULSE_GARDEN_CV_CLOCK_IN='127.0.0.1:9010 3'`. On Flipper OS put the same listen address and port selection in `cv-clock-in.txt` in the app data directory. Set the sender’s clock output to `127.0.0.1:9010 3 24` for 24 edges per quarter. Use the receiver’s reachable IP address when the ensembles run on different machines. The output port number and input selection must match.

The receiver waits for a quarter-note boundary and the next edge. It plays one edge interval behind the sender so it can interpolate events between the two sender timestamps on its own 48 kHz audio clock. Higher pulse resolutions shorten that startup delay. Notes, ratchets, quantized recalls, modulation phase and beat-based morphs follow the incoming pulses. A source stall holds the last musical position. Seconds-based morphs still use rendered audio time. The delay follows measured source tempo within its 50–200 BPM range. The saved project tempo remains available for internal playback.

A sender transport restart re-arms the receiving ensemble at its beginning. After a local pause, resume waits for the next quarter and starts at beat one. The browser’s playback diagnostics show the clock listen address, port, measured tempo and packet counters. Remove the listen setting and relaunch to return to the internal clock.

## Simulated instrument pitch and trigger outputs

To mirror the bass on an external simulator, put this in `cv-notes-out.json` in the Holding Pattern data directory and restart the panel. For a single launch, set `PULSE_GARDEN_CV_NOTES_OUT` to the JSON.

```json
{"address":"127.0.0.1:9011","routes":[{"channel":3,"pitch_port":1,"trigger_port":2,"zero_note":36,"mv_per_octave":1000}]}
```

Channel 3 now sends a pitch update on output 1 and a trigger on output 2 at each sequenced onset, including ratchets. MIDI note 36 produces 0 mV and note 48 produces 1000 mV. Set a negative octave calibration for inverted pitch. Choose up to four pairs across ports 1–8, with a distinct port per function. The browser playback diagnostics show the routes and delivery counters. Mute, solo, sample choke and transport pause affect the output.

Each 18-byte UDP datagram delivers the pitch update and trigger together. It contains ASCII `N`, pitch port (one byte), 48 kHz stream frame (unsigned 64-bit), calibrated millivolts (signed 32-bit), trigger port, note number, velocity, and accent (one byte each). Integers are big-endian. Velocity 128 means Auto and accent ranges from 0 to 100. Apply the pitch before triggering at that frame.

Choose **Controls → Pitch and trigger routing** in the browser to edit the current ensemble. **Adapter defaults** uses the mappings from the host configuration. Choose **This project** to add, remove or calibrate pairs. **Apply routing** changes the playing ensemble. An empty project list silences note output. Save on the panel to keep the routes, including across bundle transfers. Each host supplies its own UDP destination. An address-only `cv-notes-out.json` enables the adapter with no default pairs.

On the panel, open **Control rate** and press **OK: Outputs**. **Add** creates a project pair. Up/Down selects pair, instrument, pitch port, trigger port, zero-volt note or octave calibration. Left/Right edits the field. Selecting an occupied port exchanges the two assignments. **Fine** changes octave calibration in 1 mV steps. **Remove** deletes the selected pair. On **Routing source**, select **Adapter defaults** to restore host routing. Press **Save** to persist the choice.

Each pitch/trigger pair can also drive a held gate. In the browser set **Gate port (0 = off)**, or choose **Gate port** in the panel output editor. Use a free port from 1–8. Adapter JSON accepts the same optional `gate_port` field. Save project routes from the panel as usual.

The gate follows the most recent note on that instrument. Written gate, duration and ratchet settings determine its length in transport pulses. Free articulation uses half of each ratchet interval. Overlapping notes can keep the gate high while their individual onsets still arrive on the trigger port. Muting, pausing, choking a sampled instrument, or removing a high route releases its gate. A gate transition is an 18-byte UDP packet containing ASCII `G`, one-byte port, big-endian unsigned 64-bit audio frame, one-byte level (0 or 1), and seven reserved zero bytes. Initialize receiver gates low. UDP delivery is unacknowledged.

## Simulated continuous CV output

To send a control voltage to a UDP receiver, place the following JSON in the app data directory as `cv-out.json` and launch the panel. Desktop launches can also supply the JSON in `PULSE_GARDEN_CV_OUT`. This example sends the first instrument’s pan on port 2 and its first modulation route on port 6.

```json
{
  "address": "127.0.0.1:9080",
  "routes": [
    {"port": 2, "channel": 1, "source": {"parameter": "voice.pan"}, "range": [-100, 100], "millivolts": [-5000, 5000]},
    {"port": 6, "channel": 1, "source": {"route": 1}, "range": [-18, 18], "millivolts": [3600, -3600]}
  ]
}
```

To control external equipment independently of the internal sound, select **CV value** under **Instrument**. It ranges from −100 to +100 and defaults to zero. Pick **CV value** as a modulation destination for either or both slots. In the continuous CV mapping, select the same instrument and **CV value** as the source (JSON parameter ID `output.cv_value`). The adapter sends the combined value after route smoothing, scaling, and clamping. For bipolar ±5 V, set the input range to [−100, 100] and the millivolt endpoints to [−5000, 5000]. Removing the instrument from the active ensemble sends zero millivolts.

Choose up to eight distinct ports from 1–8. Other parameter sources read their current project values in registry units. A route reads the displacement after smoothing for modulation slot 1 or 2 in its destination’s native units. Inactive routes send zero millivolts. Source values clamp to the input range and scale linearly between the two voltage endpoints. Reverse the endpoints for an inverted output.

To keep assignments with the ensemble, go to **Project/settings → Control rate → CV out** (C on desktop). Press **Add** to create a pan output. Up/Down selects the routing source, mapping, port, instrument, signal source, input endpoints or millivolt endpoints. Left/Right edits the selected field. **Fine** switches the endpoint increments to one unit. **Save** stores the mappings with the project. An empty project mapping silences the outputs. Switching the routing source to **Adapter defaults** restores the local configuration.

In the browser, open **Continuous CV routing**, select **This project**, edit the mappings and choose **Apply routing**. Save on the panel to keep the change after restart. Removing a driven port sends it a final zero. Projects carry their calibration and port assignments between installations. Each installation supplies its own UDP destination.

Each assigned port sends 100 updates per second of rendered audio, including steady values. Each 18-byte UDP packet contains ASCII `V`, a one-byte port, a big-endian unsigned 64-bit audio frame, a big-endian signed 32-bit millivolt value, and four reserved zero bytes. The browser diagnostics show the destination, number of routes, packets sent, queue drops and socket errors.

## Browser ensemble editor

Launch the desktop panel with the optional web editor enabled.

```sh
PULSE_GARDEN_WEB_LISTEN=127.0.0.1:8787 scripts/run-desktop 1
```

Open `http://127.0.0.1:8787/` on that computer. Choose an instrument across the top, then a group under **Controls**. Use the slider, number field, menu or switch to edit a parameter. Releasing the slider commits its value. The editor shows the current project and active instruments and follows panel edits while playback continues. Save from the panel to keep the edits. Closing the browser leaves the performance running.

The editor is off by default. To enable it across restarts, put the numeric loopback address and port on one line in `web-listen.txt` in the Holding Pattern data directory. Remove the file and unset the environment variable to disable it on the next launch. Use the exact address printed at startup, including its port.

Choose an instrument, then **Controls → Sequence editor**. The grid shows the full active length, up to 128 steps. The selected step is highlighted and the orange underline follows the audio clock. Choose **Written phrase** to enter notes or rests. Changing back to **Generator** retains the written phrase. A new written phrase starts with rests.

Select a step to edit its note, accent, chance, ratchets, gate, duration, velocity, timing offset or glide. A velocity of 128 selects Auto. A duration of 0 selects Auto and gate 0 uses Free. If the panel changes the same field before a browser edit arrives, the editor asks you to check the current value. The edits use the instrument’s panel undo history and project save.

Under **Phrase range tools**, choose the first and last steps and one of the panel’s 29 adjustments. **Up** and **Down** perform the same operations as in the panel’s phrase tools. For example, choose **Duplicate/cut** and **Up** to copy the selected steps after the range, including their expression and patch locks. **Down** cuts the selection. The loop can grow to 128 steps.

Choose **Controls → Modulation matrix** to see both routes on every active instrument. Select a cell, choose its source and destination, and set the depth. **Apply route** publishes the settings while playback continues. The live displacement readout shows the applied route’s contribution in destination units. **Reload route** discards staged changes and reads the panel settings again. A panel edit to the same route prevents a stale browser draft from replacing it.

The editor supports polarity, curve, combination, offset, limits and slew. Source-specific controls include input jacks, generator instruments, clock divisions, envelope times and up to sixteen function or step levels. Temporarily switching matrix cells retains staged edits in the open browser. Save the project from the panel to keep applied routes across restarts.

Choose **Controls → Performance macros** and select bank A or B. Start with Intensity or Spatial depth, or add mappings individually. Each mapping has an instrument, destination, curve and two percentage endpoints. Reverse the endpoints to make a destination fall as the macro rises. **Apply mappings** stores the bank in the current project. **Apply and perform** also moves enabled destinations to the chosen macro value. Save on the panel to recall the bank after restart.

Choose **Controls → Scenes** to capture the playing ensemble into one of four slots. **Capture groups** selects the parts of the sound the slot will restore. Copying a scene keeps those groups. For recall, select a timing and, for a delayed recall or fade, a bar count. **Pattern end** follows the instrument selected at the top of the browser. The slot buttons show which scene is queued and which was last recalled. Use the panel’s project save to keep captures and recall settings after restart.

Under **Scenes → Scene chain**, arrange up to 16 steps. For each step choose a scene, hold and fade lengths in bars, fade curve, repeat count, chance of advancing and follow action. Insert or move steps, then choose **Apply chain**. **Start on next bar** runs the arrangement on the panel’s audio clock. Each referenced scene must have a capture. **Stop chain** holds the current mix. Save the project on the panel to retain the arrangement.

**Controls → Playback diagnostics** shows the active stereo stream’s requested and observed buffer sizes, audio-clock position, cumulative callback and frame counts, mean and maximum render times, and percentage of the available render budget used. Peaks, underruns and errors accumulate from stream startup. Compare measurements on the machine that is running the panel. The browser reads the panel’s CPAL stream even when it runs on another device through a forwarded connection.

The **System resources** readings under Playback diagnostics come from the panel host. Process CPU includes all panel threads and uses one fully occupied core as 100%. The first reading appears after two samples. Resident memory is the panel process’s physical memory in MiB. Storage covers the filesystem containing the project directory and shows its capacity, used space and bytes available to the panel user.

Playback diagnostics also counts the Plaits instances that rendered the latest DSP block, sample playheads still active at its end and modulation routes with a live contribution. A Plaits voice can keep rendering during a fade or while muted. A route contributing zero at a waveform crossing still counts. These readings follow the audio callback and clear when the output is unavailable.

**External inputs** shows whether the OSC, simulated CV/gate and simulated GPIO UDP receivers are disabled, listening or unavailable. Listening receivers show their bound address and separate counts of accepted datagrams, rejected datagrams and socket errors since launch. A valid CV/gate or GPIO input counts even if no project mapping uses it. **Event queues** shows waiting items and capacity for browser requests, completed instrument cycles, scene-chain requests and updates, and scene-fade updates. These are instantaneous readings and short-lived bursts can drain between browser polls.

Each receiver in the channel API reports its provider ID, label, kind and active state. An unavailable input reports its own setup error while the other configured inputs continue working. [Register an input provider](Development.md#register-an-input-provider)

Playback diagnostics also show setup failures for individual outputs. MIDI, CV clock, pitch/trigger/gate and continuous CV open independently, so one unavailable port can be diagnosed while another keeps playing. [Register an output provider](Development.md#register-an-output-provider)

The panel and optional web editor share one live project. For example, turning tempo up on the panel continues from the last web edit, and autosave records the result from either interface. The panel remains playable if the editor is disabled or its port is occupied. [Interface-client contract](Development.md#register-an-interface-client)



Under **Controls → CV and gate mappings**, add a mapping, choose one of eight input ports, select the destination instrument and parameter, then set its low and high output values. CV accepts two calibration endpoints in millivolts. Gate uses its low and high levels directly. Reversing the output values inverts the response. **Apply mappings** publishes the staged list to the panel, and **Reload mappings** reads the latest project mappings. Save on the panel to retain them after restart.

Open **Controls → Project transfer** to download the last panel save or a numbered project library slot. **Download bundle** produces a tar archive with `project.json` and the referenced user WAVs. To move a project to another panel, open its browser editor, choose an empty project slot, select the archive, and press **Import project**. Load the named slot from the panel project library when ready. Occupied sample slots are preserved and the imported project follows any remapped sounds. For a CLI .pgbundle directory, archive its contents with `tar -C ensemble.pgbundle -cf ensemble.pgbundle.tar .`.

Open **Controls → Sample library** to browse the 16 user slots and four factory sounds. Select an empty slot, choose a mono or stereo WAV and optionally normalize its peak. Import accepts up to 60 seconds at 8–192 kHz and converts to stereo 48 kHz. Occupied slots keep their existing sound. For a populated slot, use the browser player to preview it, download the WAV, or choose **Use on this instrument** to play it from the sequencer. Save the project on the panel to retain the assignment.
