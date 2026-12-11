# Architecture

| Boundary | Responsibility |
| --- | --- |
| `music::sequencing` | Sample-frame clock with an integer BPM phase accumulator and 24 timing pulses per swung sixteenth |
| `music::arrangement` | One to eight independently seeded instrument channels with separate clock divisions |
| `music::generative` | Euclidean pulse placement, minor-scale quantization, Enigma shift register, and seeded probability |
| `music::modulation` | Typed performance state, control sources and continuous modulation routes |
| `music::macros` | Named performance controls with four independently scaled parameter bindings per bank |
| `music::persistence` | Parsing explicit seeds. Patch and arrangement storage are deferred |
| `engine::synth` | One or two preallocated Plaits voices per channel at 48 kHz with per-voice smoothing |
| `engine::mixer` | Gain and pan, shared FunDSP stereo delay and reverb, smoothed master level and soft limiting |
| `panel::controls` | D-pad and soft-key actions. Mouse and keyboard send the same actions |
| `panel::audio` | Linux CPAL/ALSA output, callback metrics, and atomic state publication |
| `panel::ui` | Slint software-rendered panel on Wayland or X11 and FlipCTL Back routing |
| `panel` CLI | Desktop startup, offline stereo WAV output, and benchmark entry points |

The UI maintains one copy of `Performance` and publishes edits to a slot protected by a sequence counter. The audio callback reads the slot once. If an edit overlaps the read, it keeps the previous complete snapshot until the next callback. Audio rendering owns its voices, clocks, buffers, and effects and moves through fixed 24-frame blocks regardless of CPAL buffer size. Initialization and filesystem operations happen outside the callback. The allocation regression test exercises every Plaits model during playback.

Each track derives its random stream from the ensemble seed. A channel’s selected duration and phase offset determine its step boundaries on the shared pulse grid. Euclidean placement selects pulse candidates at those boundaries. Authored bass ratchets use the audio clock’s fractional position within the selected step. A probability check and a shift register vary accents and melodic degrees. A mutation rotates the pulses and flips a register bit. Freeze holds the current register and pulse rotation and suspends the probability gate, so the established Euclidean rhythm repeats with a held note and accent. Pitch is quantized before performance transposition. Muting masks the events and fades the associated mixer channel. Pausing holds clock phase and fades new signal while the stereo effects decay.

The seed and ordered control changes reproduce musical events. Plaits internally uses a shared atomic noise generator, so event determinism is the contract across platforms and concurrent instances. New projects activate four channels. The engine preallocates two Plaits instances per channel across eight slots. Inactive channels skip synthesis after a 28-block gain fade. Their solo flags and modulation routes do not participate in the live mix.


The stereo delay uses two preallocated FunDSP linear taps. Classic timing reproduces the original fixed taps. Free and beat-synchronized modes use equal times on both sides, and crossfeed controls how far each repeat moves across the stereo field. Feedback gain, crossfeed and low-pass coefficients are smoothed per sample. When time changes, the read positions glide over 960 frames at 48 kHz while the buffers continue recording.

The instrument mix feeds separate left and right five-voice FunDSP chorus units. Their fixed modulation seeds differ. The smoothed chorus blend feeds the master sum alongside the delay and reverb returns. The master gain and optional soft saturation precede the overload detector and limiter.

The modulation clock counts tempo-weighted audio frames from transport restart. Each route derives its cycle number and phase from that count. Sample and hold draws one value per cycle from the project seed and slot identity. Smooth random interpolates between successive values using a cubic curve with zero slope at each end. Routes sample at a project-selectable rate of 250–2,000 Hz. The engine applies polarity and response curve to each active source before signed depth and offset. An optional slew limiter advances from the last displacement toward the sampled value at a fixed rate per audio frame. Bypass clears its history and a new destination starts at its current requested displacement. Each slot adds to, multiplies or replaces its destination on a temporary performance snapshot. A custom lower or upper limit clamps that slot’s combined result in destination units. Slots sharing a target run in order before the registry clamps the final value. This lets panel edits, macro writes and scene recall update the base value during modulation.

Multi-target macro edits run on the control thread. Each movement maps one normalized value through four ordered bindings, using the parameter registry for the final write. The audio thread receives the resulting complete performance snapshot. Projects save the macro definitions and positions alongside the actual sound, so reloading also preserves direct edits made after the last macro movement.

Gesture recording timestamps button movements with the most recent audio callback’s position on the selected clock, at sixteen ticks per quarter note or per second. The independent clock counts rendered audio frames and wraps after eight seconds, the longest gesture cycle. A transport rewind preserves its position. The control thread writes those values into sixteen loop positions using the recording route’s cycle length. The modulation clock reads the same positions at each destination’s selected period. The audio snapshot includes the held live input during recording. Project files retain the recorded points, direction, clock choice and optional frozen tick. Each route derives its own frozen position from that shared tick and its cycle length.

Bass capture observes each gated sequencer step before ratchet subdivision and mixing. The recorder retains the editable pitch, accent, ratchet count and patch locks, and marks a rest when the sequencer emits no note. The audio callback publishes finished cycles through a bounded queue. The panel retains four, checks cycle continuity and clock settings, and maps them back onto the absolute track phase before entering the written editor. This preserves the placement of a multi-cycle phrase against other tracks.

## Reusable bass patterns

The shared music crate captures a bass phrase independently of the project. Its versioned library file stores written notes, source mode, grid length, rate, phase, rotation, Euclidean hit count, accents, chance, ratchets and three Plaits lock lanes. Loading applies just those fields to the live performance. Generated phrases take their seed, harmony and instrument settings from the receiving project. The panel uses the same phrase representation for edit history and publishes library files on the UI thread through the existing atomic storage path.

## Plaits voice assignment

Each channel owns two preallocated Plaits instances. In two-voice mode the allocator remembers their last assigned pitches and which instance triggered least recently. When pitch reuse is enabled, a matching note retriggers its instance. Otherwise an unused instance takes priority, followed by the selected policy. It can replace the oldest voice or the voice with the lowest or highest pitch. Pitch ties use age. Returning to mono or restarting transport clears the allocation history. The audio callback receives the two per-channel policy settings with the rest of the performance snapshot.

## Instrument names

Version 3 stores the active channel count and retains settings for all eight slots. Opening a four-channel project extends its names, mixer scenes, modulation routes and timing arrays with instrument defaults. The project stores the display name for each channel alongside its ensemble settings. Macro bindings and routing use channel indices, so a rename preserves every assignment. The panel owns the in-progress text edit and publishes a completed name through the normal project save and autosave paths. The real-time performance snapshot contains only musical state.

## Written instrument parts

Version 4 stores an optional 128-step pitch array per instrument. Zero represents a rest. An independent source switch can bypass each stored array so generator playback preserves previous edits. The project reader migrates the earlier bass array into channel 3. The callback receives a mask of present arrays and packed eight-note words through its sequence-checked snapshot. Each track indexes its notes by its own sample-clock step, loop length and rotation before applying pitch settings. Version 6 stores the hybrid source on each channel. When opening an older project the reader assigns the former bass source to channel 3. The audio snapshot carries each source beside the corresponding instrument’s step data. Named pattern slots record the originating channel so a transfer can preserve its automatic clock division and Euclidean pulse count when the receiver has different defaults.

## Step expression and repeated hits

Version 5 stores accents, trigger probability, ratchets and three Plaits parameter lock lanes for each instrument. Migration moves older bass lanes into channel 3. A probability draw is addressed by ensemble seed, instrument, cycle and step. The original bass seed stream is preserved. Each channel keeps its own frozen cycle and pending repeat group. The scheduler samples the shared transport independently for each group and passes the original event’s accent and locks to each repeated hit.

## Capturing instrument cycles

Each active sequencer track records its gated events on its own clock. Each complete cycle carries the instrument index, effective clock division, length, phase offset, project seed and transport restart counter. A bounded queue carries complete cycles from the audio callback to the panel. The panel retains four per instrument and checks continuity before applying a capture. Written playback reuses pre-transpose pitches and the original expression on each hit. For generated notes in Auto pitch mode, capture stores the quantized pitch so that switching to written playback preserves the melody.

## Per-step gates

A gate value of zero preserves the Plaits trigger pulse and patch decay. An explicit gate uses 1–100% of the track division divided by its repeat count. The engine compares each allocated voice’s deadline with fractional transport position each 24-frame block, so an in-flight gate follows tempo and swing. Timed gates drive the Plaits trigger input and release the instance’s smoothed gain before channel filtering and effects. The gain gate follows the same eight-slot delay as the Plaits trigger. A fresh attack interrupts a held trigger with one low block so the next rise retriggers the model.

## Per-step velocity

Each allocated Plaits instance latches velocity with the note. Explicit values from 0 to 127 scale its level input during the delayed trigger and its output gain. Models that respond to level can change their attack or low-pass gate response. The output gain also gives already-enveloped models a velocity response. Accent scales gain after synthesis independently. Auto keeps the level input unpatched and the velocity gain at unity. An absent velocity lane decodes to Auto for every step, and saving omits trailing Auto values.

## Note duration

Each written note can specify its length in local track steps. The sequencer carries that length into the event, captured cycle and repeat group. The engine schedules a release per allocated voice using the track division at the onset, the note length, the gate percentage and the repeat count. The musical clock follows tempo and swing until release. Ratchet onsets remain inside the originating step. A rest leaves existing deadlines in place. Voice reuse replaces the previous note and its deadline.

## Per-step Plaits patch locks

The parameter registry supplies the panel ranges for model, harmonics, timbre, morph, decay, LPG color, auxiliary mix and FM depth. An unset step follows the instrument control. A set step stores the value as its offset from the descriptor minimum plus one, reserving zero for an unset lock. This preserves the negative half of the FM range and both model endpoints. On each trigger the allocated Plaits instance latches all eight optional values. The next trigger on that instance replaces the whole set. Named patterns, cycle capture, range rotations and the audio snapshot use the same lane order.

### Per-step timing

The transport keeps scene boundaries on the nominal grid. The sequencer schedules a written or hybrid note using its source step’s signed offset in 96 PPQN pulses. Rotation moves timing with the note. The scheduler remembers the last triggered grid position so moving a sounding note later during playback cannot strike it twice. Each offset is limited to half the track division minus two pulses, up to twelve pulses. This leaves room for four separate ratchet attacks even when adjacent notes move toward one another. Repeats can move closer together while explicit note durations still use the original division. The cycle recorder preserves the offset for editable replay.

### Portable instruments

Each library entry owns one channel, its two modulation routes, its retained pattern and step expression, its generator selection, and its length and phase offset. The panel validates the entry with the project's channel rules before publishing it to a slot. Loading updates one destination channel in the live state. A transferred generator retains its source role, which selects its pitch register, rhythmic defaults, Enigma stream, probability draws and random modulation streams. Voices still allocate and mix on the destination channel. The receiving project supplies its transport, seed and global harmonic context.

### Instrument macro bindings

Version 2 instrument files capture only destinations owned by the source channel in macro banks A and B. Global effect bindings stay in the ensemble even when their stored voice index matches the selected channel. On load the UI prepares both banks before changing the instrument. It retargets each captured binding, replaces the receiving channel’s bindings in order and preserves unrelated destinations. If the resulting bank exceeds 64 bindings, the entire load fails before either bank or the channel changes. Moving the macro publishes one combined parameter snapshot to the engine. Project version 7 accepts variable-length banks and migrates earlier four-binding banks. Version 1 instrument files retain the receiving ensemble’s mappings.

### Generated pitch from a note pool

The Brownian and Weighted sources use a per-track random stream separate from rhythm, trigger probability and Enigma. Brownian walks the sounding notes in step order with cyclic endpoints. Weighted uses integer tickets proportional to their authored accents. In generated rhythm mode both use a built-in octave of pitches. Selection takes place once per triggered step, before pitch processing and voice allocation. Ratchets repeat the chosen event. Freeze holds the pool position, and a per-channel mutation can change the next choice. All scans are bounded by the 128-step pattern capacity and use borrowed slices on the audio thread. Transferred instruments inherit their generator role’s seed stream.

### Chaotic and envelope modulation

Each modulation route derives its stream from the project seed, generator role and slot. Logistic chaos uses the recurrence `x[n+1] = 3.97 * x[n] * (1 - x[n])`. Each group of sixteen cycles starts from a seed-derived value in [0.1, 0.9]. The route interpolates to the next knot, including at group boundaries. Evaluating a late transport position takes at most fifteen recurrence steps. Restart and control-rate changes require no stored trajectory.

The generative envelope uses three independently indexed draws per cycle. Attack occupies 10–60% of the cycle, peak level spans 50–100%, and the release reaches zero at 72–100% of the cycle. The route maps this level to its bipolar input range before applying the selected polarity, curve, depth and limits. Both sources run from the audio block clock and preserve the original parameter value in the project.

### Note-driven modulation

The control clock retains the latest scheduled event for each instrument. A DSP block first evaluates pitch destinations using the preceding strike, then schedules new events using that transpose. After scheduling it latches the resulting pitch, velocity and accent, including ratchet attacks. The remaining destinations use those values immediately on the same block. This ordering gives note-to-pitch feedback a one-strike delay and evaluates smoothing only once per route per block. A rest leaves the held value intact. Transport restart, channel deactivation or a generator role change clears the affected history. Until a channel strikes, its note-driven routes leave the base parameters alone.


Each instrument tracks the audio frame of its most recent strike and its end in transport pulses. Both routes can read this gate with independent stage settings. Attack-decay runs to zero after each strike. ADSR begins release at the level reached at gate-off, even during attack or decay. The audio clock measures stage durations in frames while the transport measures note lengths in pulses, so tempo changes during a note affect when release starts. Pausing freezes the envelope clock. A ratchet starts a fresh attack on the same instrument.

### Seeded random walk

Random walk uses nine evenly spaced levels. Eight signs determine the current level, and each musical cycle replaces one sign with the next seeded choice. This permits an upward step, downward step or hold, with a tendency toward the middle of the range. Two indexed random words reconstruct the level at any cycle, independent of control rate and without replaying elapsed beats. Route smoothing can interpolate the held values.

### Beat and bar phase

Beat phase takes its period from the meter denominator. Bar phase multiplies that period by the numerator. The panel, harmony boundaries and these routes share the meter’s sixteenth-note units. The modulation clock derives position from accumulated BPM-frames since transport start, with quarter notes as its time base. Swing shifts event times against this grid. Grouping two, four or eight beats or bars extends the ramp across the whole group. Editing the meter recalculates the route position on the next DSP block, including during pause.

### Sequence position

The ensemble resolves each track’s step onset once per pulse. Before it generates notes, the control clock latches the logical track step, including rests and skipped triggers. A sequence-position route reads the rotated index within the current track length. Unipolar position spans 0% at the first index to 100% at the last. A one-step track stays at 0%. The route begins when the first onset arrives and holds during pause. Ratchets reuse the parent step. Resolving onsets before pitch modulation lets a position route transpose the note on that very step, including early and late triggers. Note-derived pitch feedback still reads the previous strike.

### Authored step modulation

Each route stores sixteen percentage levels and a playing length from one to sixteen. Its quarter-note cycle is divided evenly among the active steps. A shorter length retains levels beyond the end for later use. The control clock selects a level from absolute transport phase, then applies the usual polarity, curve, depth, limits and smoothing. A paused transport holds the phase and the editor can change the current level. Project and instrument files omit the default table of sixteen 50% levels. The panel publishes the length and both eight-byte halves of the table in the existing audio snapshot.

### Musical clock pulses

A clock route reads the current sequencer pulse before pitch modulation and event dispatch. Each division stays high for its first quarter. The sequencer supplies 96 pulses per quarter note and applies swing to their timing. Track mode uses the local instrument’s active division and starts at its phase offset. An explicit division uses the shared transport origin. Pausing sends the low level. Resuming rejoins the same pulse position, and restarting resets the transport origin.

### Function generator

A Function route reads the same local point table as Step mod. Between two points it linearly interpolates their levels at the control rate. The final segment returns to the first point, and a single point holds its level throughout the cycle. Switching sources preserves the entire table, including points hidden by a shorter length. The panel draws the outgoing segment of the selected point in white so that edits can be seen against the rest of the curve.

### Plaits patch modulation and macros

Patch routes and macros use the same registered ranges as the instrument panel. A route computes a temporary channel value for the DSP block. A macro writes the channel’s base patch. The synth resolves each sounding voice’s note locks before constructing its Plaits patch and blending the main and auxiliary outputs. A lock can therefore keep one voice’s model or shaping fixed while a second voice on the same channel follows the route. Instrument transfer reassigns local patch bindings to the receiving channel.

A channel with sample slot zero uses Plaits. Slots 1–16 refer to decoded user WAVs and 17–20 select the bundled one-shots. The panel loads a referenced slot on the control thread before publishing the channel snapshot. A session-wide sample bank shares immutable stereo frames across instruments. The callback reads initialized entries without waiting, allocating or dropping assets. Two fixed playheads per instrument follow the existing note allocation policy. Interpolation maps MIDI note 60 to the original sample rate. Sample audio enters the same per-channel drive, filter, meter and send path as Plaits. Portable instruments, patches and projects store the slot identifier. Offline rendering prepares the active channels’ samples before creating its output file.

### Rendering and importing sample assets

The panel snapshots the current project when a render starts. The worker runs the same engine in a child process so offline Plaits noise generation has its own random state. It renders into a temporary file and publishes the completed WAV only if the destination is still free. Normalization and sample-rate conversion for panel imports also run on the worker. Each operation leaves the live transport and sample bank in place. A rendered phrase follows the selected track division and swing, while a loop ends at the first ensemble bar boundary.

### Calibrated control inputs

The music crate represents incoming CV as signed millivolts and gate state as a boolean. Project mappings translate them into the same native parameter values used by panel controls and OSC. The simulated adapter receives up to 32 UDP datagrams per 10 ms panel poll. It applies matching mappings in order and publishes the resulting performance snapshot. Brief transitions between polls can coalesce. Edge-triggered and sample-timed events need their own ordered delivery path. Project saves contain the calibration, destinations and resulting parameter values.
