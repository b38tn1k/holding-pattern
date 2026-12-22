# Holding Pattern project files

A project is a UTF-8 JSON object. The current writer emits version 7. To get an editable example with the current field names and defaults, import a factory ensemble and export it again. These commands use a temporary data directory so the example has its own working project.

```sh
project_demo=$(mktemp -d)
XDG_DATA_HOME="$project_demo" target/release/holding-pattern --import-project factory/blank.json
XDG_DATA_HOME="$project_demo" target/release/holding-pattern --export-project "$project_demo/blank-v7.json"
```

## Reading and editing version 7

The performance pad and loop bank use optional project fields. `touch_grid_pulses` counts pulses at 96 per quarter note. Omission gives the default sixteenth (24), zero gives immediate attacks, and 12, 16, 48 and 96 select the other subdivisions. `pad_tracks` has one entry per instrument. Each entry stores an optional major/minor triad (chromatic `root` 0–11, `minor` boolean) and two `hits` counts from 0 through 16, ordered Jam then Omnichord. A new track defaults to four Jam hits and manual strumming. A zero count gives no clocked hits. The optional signed `octave` offset ranges from −2 to +3 and defaults to zero. Each track also stores its Y destination, optional secondary destination, normalized endpoints, curve and capture length in bars. Omitted mapping fields retain legacy timbre behavior.

`loop_banks` stores eight lists of up to 16 versions. Slot numbers are one-based and the panel displays A through P. Each version contains the written phrase, transpose, pitch mode and optional motion. Motion stores the destination pair, phrase length in sixteenths, and 96 expression values encoded as 1–101. Its bounded list of note edges packs musical time in units of 1/256 of a swung pulse into the upper bits and a MIDI note or release (zero) into the low byte. The step projection remains independently editable. `performance.jam` stores active slot IDs, the stopped-track mask, launch grids, restart counters and audible motion. Scene loop actions capture Keep or a specific slot, its play state and a phrase snapshot. Recovery checkpoints retain each track’s cycle origin. A project without loop banks begins with the working phrase available as A.

An optional top-level `active_morph` object stores the selected instrument, both phrase endpoints, the target label and slot, the blend strategy and seed, and its timing mode. The sweep checkpoint stores elapsed clock units, interval length, last displayed position and the previous routed input. Reading the project does not require the original pattern library. A project saved after Apply or Cancel omits this object.

Each instrument can set `performance.channels[].midi_input` to a MIDI channel from 1 through 16. Zero disables note input and is the default when omitted. The registry ID is `input.midi_channel`. Output selection remains in `midi_channel`. Live keys sound on internal instruments, and the saved project retains the input assignment. Held keys belong to the live session.

The optional performance fields `routed_blend` and `scene_position` store a live scene transition. The blend contains fixed `start` and `target` scene snapshots with matching scopes and the one-based scene slot (1–4). The base position ranges from 0 to 100 and defaults to zero. Routes address it with `scene.position`. The playback checkpoint stores the held mute and solo masks so a restart between bars preserves their timing.

The optional `scene_patterns` array parallels the four mixer scene slots. The `Phrases` capture group writes an entry here. The chain editor can also attach or clear one independently. Presence of an attachment determines whether recall switches phrases, including for older scenes whose scope has no `Phrases` group. An occupied entry contains eight instrument snapshots. Each holds the written notes, all step expression and lock lanes, sequence length, rate, phase offset and generator-selection flag. While a routed blend is active, a prepared phrase endpoint may also hold that track’s captured generator settings. This lets a saved blend resume with tracks on different sides of the transition. Keeping these snapshots separate lets mixer-only scenes stay small. A chain render applies each phrase at the next boundary on the outgoing track’s grid. The incoming grid follows the project transport. A later pattern-bearing entry supersedes pending switches. A mixer-only entry lets them finish.

Each instrument in a Synth scene may include a `voicing` object with `transpose` (−24 to 24 semitones), `dual_voice`, `voice_steal` and `retrigger_pitch`. Older scene entries without this object preserve live values on recall and throughout transitions.

The Mutes group can include `channel_count` (1–8). An absent field preserves the current ensemble size, including during blends and fades. The eight project instrument slots retain their sounds and phrases when the active count decreases. The playback checkpoint’s effective removal mask includes inactive slots and instruments awaiting the next downbeat.

A scene with the `Routing` group stores eight entries in `routing`. Each entry records `midi_input` (0 disables keyboard input), `midi_channel` (0 selects internal audio) and signed `cv_value` (−100 to 100). MIDI channels range from 1 to 16. Existing scopes without Routing preserve these live settings on recall.

A scene with the `Transport` group includes a `transport` object containing tempo in BPM, swing percentage and a meter with beat count and beat unit. The capture leaves playback position, start/stop and external clock selection under performer control. Existing scopes omit this group.

A scene with the `Macros` group stores the two 0–100 positions and a sparse list of captured destinations. Each destination identifies its zero-based voice, stable parameter ID and native value. Shared parameters use voice zero. Named banks supply enabled bindings and values; a direct macro supplies its selected instrument and assigned parameter. Names, curves and binding definitions live in the project banks.

A scene with the `Modulation` group stores `routes`, an eight-by-two matrix in instrument and slot order. Each entry uses the same format and validation as a live project route. Its envelope, step levels, limits, clock and input selection are retained.

The optional `Generators` scene group stores the generator-enable mask and eight channel configurations in `generators`. It recalls source, role, Euclidean hits, rotation, tap, accent, chance, ratchet shift, freeze and mutation count. Project seed, running transport, authored notes and track timing remain available independently. A scope such as `Levels+Harmony+Generators` includes all three groups.

A mixer scene with the `Morph` group stores `morph_positions`, eight integer percentages in instrument order. The scope can include other groups, for example `Levels+Harmony+Morph`. A `Scenes` pattern sweep follows that instrument’s recalled position and stores its endpoints in `active_morph`.

Each instrument stores its base pattern blend in `performance.channels[].morph_position`, an integer percentage that defaults to zero when omitted. A modulation route can target `pattern.morph_position`. Applying a preview writes the resulting pattern to the instrument.

| Field | Contents |
| --- | --- |
| `version`, `name` | An integer format version and optional project name of up to 16 characters. |
| `performance` | Transport settings, unsigned 64-bit seed, active channel count, instrument settings, generator configuration, patterns, expression, modulation routes, global harmony and mixer. Preserve the seed as an integer when editing with external tools. |
| `playback` | Optional checkpoint from the most recently scheduled audio block. Includes the 48 kHz clock phase, generator cursors, modulation state and pending ratchets. The checkpoint seed must match the ensemble. |
| `channel_names` | Eight instrument names, each 1–16 characters. Array index zero is channel 1 on the panel. Reducing the active channel count retains hidden instruments. |
| `assignments`, `macros` | Two direct macro targets, plus optional named multi-target banks. Assignments use stable parameter strings such as `voice.morph`. Run `pulse-garden --list-parameters` for the registry and value limits. |
| `mixer_scenes`, `scene_timing`, `scene_bars`, `scene_chain` | Four optional scene slots, recall timing, a 1–64 bar interval and up to 16 chain entries. Each scene records its capture scope. Chain entries refer to slots 1–4. Each entry’s `curve` is `Linear`, `EaseIn` or `EaseOut`. Omitting it selects `Linear`. A zero-bar fade cuts immediately with any curve. |
| `phrase_references` | Editor baselines keyed by one-based channel number. Each reference retains its own phrase, model and sample slot for Revert. |
| `performance.gpio_outputs` | Eight logical output lines in order. Each entry is `"off"`, `"transport"`, `{"gate":1}`, `{"trigger":1}` or `{"clock":24}`. Gate and trigger take an instrument number (1–8). Clock takes a positive divisor of 96 in pulses per quarter note. Omitted when every line is off. The receiver address is a host setting. |
| `performance.clock_route` | Optional simulated clock mapping. Omitted or `{"mode":"adapter"}` inherits the host settings. `{"mode":"off"}` suppresses clock packets. For `"mode":"project"`, supply a port from 1–8 and `ppqn` equal to a positive divisor of 96. |
| `performance.cv_routes` | Optional continuous output assignments. Omit to inherit adapter defaults, or use an empty list to silence them. Each mapping contains one output port, instrument, registry parameter or modulation slot, input range and millivolt endpoints. The UDP destination stays local. |
| `performance.note_routes` | Optional list of up to four pitch/trigger pairs with instrument, port numbers, optional gate port (0 for Off), zero-volt note and signed mV per octave. Omit to inherit the host adapter defaults. An empty array silences note output. The UDP destination belongs to the host. |
| `performance.channels[].midi_channel` | Omit or set to 0 for the internal sound. Values 1–16 route that instrument to a MIDI channel on the local output port. Its Plaits and sample settings remain available when switching back. |
| `osc_mappings` | Up to 64 literal OSC addresses. Each entry contains `address`, ascending finite float `input` endpoints, one-based `instrument`, registry `parameter` and two native-unit `output` endpoints. Output endpoints may descend. Matching entries run in list order. Missing mappings default to an empty list. |
| `gpio_scenes` | Eight logical input lines in order, each with optional `rising` and `falling` scene slot numbers (1–4). For example, `{"rising":2,"falling":1}` recalls slot 2 on press and slot 1 on release. Omitted when every line is unassigned. |
| `gpio_transport` | Eight line assignments in order. Each has optional `rising` and `falling` actions, for example `{"rising":"Start","falling":"Stop"}`. Valid actions are `Start`, `Stop` and `Continue`. An empty object leaves that line unassigned. The field is omitted when no line has an action. |
| `gpio_mappings` | Up to 64 digital level assignments. Each has a logical `input` line (1–8), one-based instrument `channel` (1–8), registry `parameter` and two integer `output` values in native units for low and high. One line can drive several parameters. An absent list means no assignments. |
| `midi_mappings` | Optional list of up to 64 mappings. Each selects MIDI channel 1–16, a CC number (0–127) or 14-bit pitch bend, instrument 1–8, a parameter ID and two native-unit endpoints. Reversed endpoints invert the mapping. The selected MIDI port belongs to the host. |
| `input_mappings` | CV and gate inputs with calibration or gate range, one-based input and instrument numbers, a parameter ID and two output endpoints. |

In `performance`, the arrays `channels`, `patterns`, `expression`, `lengths`, `offsets` and `routes` address the same eight instruments. Each channel has two modulation routes. A written pitch pattern contains 16 or 128 integers. Zero is a rest and pitches range from 24 to 127. A null pattern selects generation. The generator mask can also select generation while retaining written notes. The active loop length is independent of the stored length. Expression lanes such as accents and probabilities may omit trailing default values. Timing offsets are signed pulses. Preserve hidden steps when shortening a loop.

Panel Save, named project copies and autosaves made after edits retain the latest available playback checkpoint. Loading restores the saved playing or paused position. Synthesis voices, sample playheads and effect tails start fresh. Older projects start from beat one. For an editable record of generated notes, use **Capture cycle**. The standard project renderer resumes the saved musical state. Supplying a seed explicitly starts a fresh render at beat one. Chain rendering starts the chain at beat one.

The optional channel and phrase field `trigger_chance` accepts 0–100. An omitted field means 100%. The routing destination is `pattern.trigger_chance`.

Each channel can store a bipolar `cv_value` from −100 to 100 (default 0). It travels with the instrument. A continuous output mapping with source `{"parameter":"output.cv_value"}` takes the effective value of that channel after its two modulation slots. Port assignment, input range and output millivolts remain properties of the CV mapping.

The optional signed channel and phrase field `ratchet_shift` ranges from −3 to +3 and defaults to zero. Its registry ID is `pattern.ratchet_shift`.

## Earlier versions

| On-disk version | Conversion when loading |
| --- | --- |
| 1 | Convert the two numeric macro target indices into parameter IDs. |
| 2 | Expand four instrument positions to eight, preserve the first four and keep four active. Expand channel names and stored mixer scenes. |
| 3 | Move the bass pitch array into instrument 3 of the per-channel pattern bank. |
| 4 | Move bass accent, chance, ratchet and lock lanes into instrument 3’s expression. |
| 5 | Move the shared bass source selection into the bass channel. |
| 6 | Validate legacy four-binding macro banks and retain them in the variable-length bank format. |

Conversions run in order in memory. Export or manual save writes the current format. An unsupported version or invalid value reports an error before import replaces the working project.

## Files, samples and recovery

The Linux data directory is `$XDG_DATA_HOME/pulse-garden`, with `~/.local/share/pulse-garden` as the default. The manual slot is `project.json`. The panel checks for changes every two seconds and writes them to `autosave.json`. Startup prefers a valid autosave and falls back to the manual slot if the draft is unreadable. Manual save writes and syncs the draft, renames it over the manual slot and syncs the directory. Named copies live under `projects/project-01.json` through `project-16.json`.

For transfer with user audio, export to a directory ending in `.pgbundle`. It contains `project.json` and referenced user samples under `samples/sample-NN.wav`. The numbers are two-digit slot IDs from 01 to 16. Import validates the assets and resolves destination slot collisions. Plain JSON carries slot references. The receiving installation supplies the audio for those slots.

The project model and loader define validation and migration behavior. [Project model](../crates/music/src/project.rs) · [JSON loader](../crates/panel/src/storage.rs) · [Portable bundles](../crates/panel/src/project_bundle.rs)


If the app exits abruptly during recording, the recordings folder can retain a timestamped `.wav.part` and a hidden `.pulse-*.tmp` event file. Relaunch leaves those files in place. Finalized WAV and JSONL files remain available, and subsequent takes receive new names. [Interruption test](Verification.md#interrupted-simultaneous-recordings)

## Parameter catalog

Run `pulse-garden --list-parameters --json` to discover the stable IDs used in project mappings and OSC addresses. Each array entry gives the name, description, numeric range, step, unit, value type and DSP response. The eight entries in `defaults` follow instrument slots 1 through 8. Normalization is linear over the native value range. Choices use integer indices and switches use 0 or 1.

Use `modulatable` for a destination in a channel’s modulation routes, `direct_macro` for either direct macro assignment, and `mapped_macro` for a binding in a named macro bank. For example, instrument pan supports a modulation route and a named macro binding. `automatable` and `persistent` describe parameter eligibility. The existing tab-separated listing remains available with `--list-parameters`.

Choice parameters also supply a `choices` array in native index order. For example, model 10 is Two-op FM, and sample slots 17–20 select Kick, Snare, Closed hat and Zap. The panel and the browser editor read the same choice labels.


An OSC mapping such as `{"address":"/desk/fader","input":[0,1],"instrument":3,"parameter":"voice.pan","output":[-100,100]}` clips incoming numbers to the input range and rounds the scaled result to the nearest registry unit. Literal addresses can use up to 240 printable ASCII bytes with nonempty slash-separated components. OSC pattern characters, spaces and the built-in `/pulse-garden/` prefix are reserved. The receiver’s listening address stays in host configuration.

## Musical performance takes

A `performance-*.jsonl` file starts with a version 1 `pulse_garden_take` header, a sample rate of 48000, a project with the current generator and clock checkpoint, and the live inputs at capture start. Its performance contains the effective macro settings. The recorder observes pattern morphs after they are applied to the phrase. User samples are referenced by slot.

Each subsequent line carries a `frame` relative to the first recorded DSP block and a `command`. Frames advance in multiples of 24. Multiple commands may share a frame and apply in file order. A parameter edit stores the registry ID, instrument 1–8 and value. Transport, momentary inputs, keyboard notes and scoped scene recalls have distinct commands. A compound pattern edit can replace the performance state. Clock changes and checkpoint restores retain timing across clock changes or project recalls. The final `end` frame gives the duration. Replay publishes a new WAV only after the complete take validates and renders.

A transport scene can change speed on the pulse that triggers it. A `scene_clock` take entry records the outgoing tempo, swing and meter for that DSP block so replay reaches the same pulse before the new settings take effect.
