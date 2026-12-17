# Environment and deployment

## Host setup performed

The workspace was empty and its exposed `.git` directory did not contain repository metadata. Development ran on Ubuntu 24.04.5 LTS, x86-64, with approximately 691 GiB of free storage at discovery. GCC, pkg-config, ALSA utilities, and Python were present. Rust and QEMU user emulation were installed locally in the workspace. System packages and apt configuration were left untouched.

- `.local/cargo` and `.local/rustup` contain the Cargo cache, Rust 1.92.0, rustfmt, clippy, and the AArch64 Rust standard library.
- `.local/debs` and `.local/sysroot` hold Ubuntu ALSA development metadata for x86-64, the GCC 13 ARM64 compiler and glibc 2.39 sysroot, and QEMU user mode. `scripts/cargo-local` points the linker at the host's existing versioned ALSA runtime when building with the extracted native package.
- The deployment follow-up added Ubuntu ARM64 ALSA 1.2.11-1ubuntu0.6 to `.local/sysroot` and extracted Ubuntu QEMU system, AArch64 UEFI, btrfs tools, and PulseAudio utilities into `.local/emulator-tools`. The cross and emulator scripts detect both sets automatically. The emulator wrapper points a workspace-local copy of the pinned tool at the extracted UEFI firmware.
- `.local/upstream` holds the pinned checkouts. Re-run `scripts/upstreams` to populate these from a fresh checkout. The checkouts serve as references except for the Plaits revision Cargo fetches and the tools invoked by the package and emulator scripts.
- Build outputs live in `target/`. The demo WAV and packaging outputs belong in `out/`.

On a normal Ubuntu host, use the [Ubuntu setup prerequisites](OVERVIEW.md#run-on-ubuntu-2404) and the standard apt packages for the cross compiler and QEMU. Project scripts acquire no root privileges. Cargo dependencies are locked in `Cargo.lock` and Git checkouts in `upstream.lock`.

## Register a sequence transformer

Add a Rust module under `crates/music/src/transform/`, declare it in `transform.rs` and append its entry to the `modules` list in `register_transformers!`. The entry supplies a variant name, panel label and function matching `SequenceTransformer`. The variant’s snake_case spelling is its protocol ID. Keep published names and registration order stable. The panel and the browser read the same registry.

The function receives the mutable performance, a zero-based instrument index, an inclusive range of zero-based steps and direction (−1 or +1). The panel and web editor call `try_adjust` to validate the written phrase and range before dispatch. A module that rejects an edit returns a `TransformError` before changing the performance. The panel owns undo and redo. The browser checks its expected loop length before applying an edit. The existing Pitch order module shows how to change notes while keeping expression and rests in place. [Pitch order implementation](../crates/music/src/transform/pitch_order.rs)

## Register an event generator

Implement an `EventGenerator` in the music crate and register its function and performer-facing name in `PatternSource::generator`. For a new source, append its variant to `PatternSource` and its `ALL` list. Existing variant names appear in project files and their positions appear in parameter and scene data. The panel and browser read the registered name. Drum fills shows how a generator can supply extra strikes to the shared written and Euclidean event paths. [Compiled generator interface](../crates/music/src/arrangement/event_generator.rs)

The audio clock calls the function once per resolved instrument onset. `EventStep` supplies the effective performance, instrument index, logical step, source step, frozen or current cycle, seed and active harmony. Return a rest or a sounding event with the pitch to retain in a captured phrase. Keep mutable musical memory in the instrument’s `GeneratorState`, which is checkpointed between pulses. Give new state fields serde defaults for existing project files. Keep generator work bounded and free of allocation, locks and I/O. The sequencer applies the channel trigger chance, accent depth and ratchet adjustment after generation.

## Register a modulation source

Register the function in `Wave::modulation_source`. Choose `Clocked` for sources sampled at the project's control rate. Its function reads phase, cycle, the route’s deterministic random stream, recorded gesture and editable points. Choose `Live` for sources that follow note, controller, transport or generator changes in the current routing stage. Its function reads the base and effective performance, the destination instrument and its latched event, step or pulse. Return a bipolar value in −1 to +1, or return `None` from a live source while its input is unavailable. Keep both callbacks bounded and allocation-free. The clock handles scaling, slew and combining destinations. [Source functions and registration](../crates/music/src/control_clock/source.rs)

For a new source append the variant to `Wave`, its `ALL` list and its label table. Preserve existing names and positions for project and scene recall. The panel’s Modulation view and the web route editor use this same catalog.

## Register an instrument engine

Implement `engine::instruments::InstrumentEngine` in a compiled Rust module. Its factory constructs one independent instance per channel before playback. Each block supplies the effective channel parameters, optional sequenced or live event, transport and gate timing, and a borrowed stereo clip for sample playback. Render up to 24 stereo frames at 48 kHz into the supplied block. Channel processing, metering and effects sends follow the instrument. Keep rendering, release, choke and reset bounded and allocation-free. [Instrument interface](../crates/engine/src/instruments.rs)

The standard factories register the Rust Plaits voices for slot zero and the sampler for positive slots. The sampler reports active playheads so that retiring channels can finish a one-shot or release. Plaits reports the number of voices it rendered in the block. To supply an alternative compiled implementation for either source, pass `InstrumentFactories` and the desired channel processors to `Engine::with_instrument_engines`. Both the desktop and the ARM64 application use the standard factories. Project sound selections retain their existing model and slot values.

## Register an input provider

Define an `InputProvider` in the panel module for your device or protocol. Append it to `INPUT_PROVIDERS` in `crates/panel/src/input.rs`. Give it a unique stable ID, a performer-facing label, a diagnostics kind and an open function. Existing entries keep their positions in the web API. The panel opens each provider independently at startup, and the web diagnostics use the registry labels. [Input provider interface](../crates/panel/src/input.rs)

The open function receives the shared audio parameters, playback availability and a receiver report. Return `Ok(None)` for an unconfigured provider, an error for setup failure, or a `PollInput` closure that owns the open connection. The panel polls active providers every 10 ms. Bound the work per poll and report whether the controls changed so the panel can publish the edit. For callback-based input, hand messages across a bounded queue. MIDI keeps its direct note queue and waits for playback to acknowledge transport changes. OSC and simulated CV/gate use `open_datagram` and process up to 32 datagrams per poll.

## Register an output provider

Implement `FrameOutput` and add the provider’s stable ID, display label and factory to `OUTPUT_PROVIDERS` in `crates/panel/src/output.rs`. The factory runs before CPAL starts. Return `Ok(None)` for a disabled route, a setup error if a configured route fails, or a `Connection` containing the sender and its optional worker handle.

The audio thread calls each active sender after rendering a frame. Use its frame number for sample-stamped events and its buffer start and offset for scheduled delivery. The performance and engine references are valid for that call. Keep device writes on the worker and use a bounded, nonblocking queue from the callback. Shutdown drops the stream and its senders before joining the workers.

## Register an interface client

Register an `InterfaceClient` in `CLIENTS` in `crates/panel/src/ui/clients.rs`. Its attach function runs once on the panel thread. The Slint panel binds window events there. The optional web editor binds a loopback listener and returns a `QueuedClient` to process its bounded request queue. A disabled client can return `Ok(None)`. A client that fails to attach reports an error, and the remaining clients still run.

Each queued client receives the same editable controls, audio parameters, optional playback statistics and input-provider reports. Process a bounded number of requests per poll and return true when a command changes musical state. The host stages phrase and chain changes, publishes the audio state and refreshes the panel. Read-only requests leave the audio revision intact. The web client processes up to eight requests per poll and its network thread never borrows the panel’s state.

## Register a channel audio processor

Implement `engine::processors::ChannelProcessor` in a compiled Rust module. Its `process_block` method edits one `StereoBlock` in place and reads the instrument’s effective `Channel` settings, including modulation. The engine runs at 48 kHz and supplies 24 stereo frames per block. Construct any DSP nodes and allocate buffers in the factory. Keep the callback free of allocations, locks and I/O.

Add a factory to `CHANNEL_PROCESSORS` at the desired position to use it in both the instrument and the offline renderer. Each instrument gets its own instance. The stock order is drive, low-pass, high-pass, followed by channel metering and the delay and reverb sends. For an alternate compiled chain, pass its factories to `Engine::with_channel_processors`; an empty slice bypasses the channel effects. [Processor interface](../crates/engine/src/processors.rs)

The desktop launcher and ARM64 release include the Link SDK. Install a C++17 compiler, run `scripts/upstreams` from a checkout, then use `scripts/run-desktop 1`. For a direct Cargo build, add `--features link`. Source releases include the pinned Link and Asio headers and notices under `packaging/` for offline builds.

## ARM64

Use a GNU ARM64 compiler and an ARM64 ALSA development package. On Ubuntu, configure arm64 apt sources on `ports.ubuntu.com` for Noble before installing the foreign-architecture package. Keep the existing amd64 apt sources restricted to amd64. A sysroot with ARM64 ALSA is also supported.

```sh
sudo apt install gcc-aarch64-linux-gnu g++-aarch64-linux-gnu libc6-dev-arm64-cross qemu-user-static
# After configuring arm64 apt sources
sudo apt install libasound2-dev:arm64
scripts/cross flipper
```

Set `FLIPPER_PKG_CONFIG_LIBDIR` to the target pkg-config directory and `FLIPPER_SYSROOT` to the sysroot when it uses paths relative to a separate root. Handle host and target pkg-config paths separately. The project follows the pinned FlipCTL cross container's GNU target and uses the same Slint 1.17 software renderer. The official [FlipCTL cross Dockerfile](https://github.com/flipperdevices/flipctl-slint/blob/ada2dfaab0c713d9244a52727b3012cfc4938e88/ci/cross.Dockerfile) is a toolchain reference. This application also needs target ALSA, so the upstream container on its own is insufficient.

To exercise the same DSP and WAV command without audio or display libraries under QEMU user emulation:

```sh
scripts/cross smoke
qemu-aarch64-static -L /usr/aarch64-linux-gnu \
  target/aarch64-unknown-linux-gnu/release/holding-pattern --bench 8 3576
```

For the workspace-local toolchain, use `.local/sysroot/usr/bin/qemu-aarch64-static` and `.local/sysroot/usr/aarch64-linux-gnu` in the command. The smoke build sets no UI or audio host features and writes to the same binary path as the Flipper build. Re-run `scripts/cross flipper` before using the binary as a device application. `scripts/package` always builds the Flipper configuration.

## Flipper OS AppImage and QEMU guest

```sh
sudo apt install qemu-system-arm qemu-efi-aarch64 qemu-utils zstd btrfs-progs \
  openssh-client squashfs-tools
scripts/upstreams
scripts/package
scripts/flipper-emu doctor
scripts/flipper-emu smoke out/holding-pattern-aarch64.fap.AppImage 2517
```

The packaging script calls the pinned FlipCTL bundler with a 256 × 144 Wayland manifest and audio enabled. It checks the packer and ARM64 runtime hashes against the upstream tool lock and writes `out/holding-pattern-aarch64.fap.AppImage` and its SHA-256. The package declares the guest libraries needed for audio, Wayland input, and fonts. Install any missing guest packages before testing an offline launch. For hand installation on a device, place the AppImage in the guest user's `~/Apps` and launch Holding Pattern from the Apps menu. [FlipCTL application documentation](https://github.com/flipperdevices/flipctl-slint/blob/ada2dfaab0c713d9244a52727b3012cfc4938e88/docs/apps.md)

The emulator wrapper runs the pinned community `f1emu` utility under a workspace-local data directory and uses a short socket path under the host runtime directory when needed. The smoke command installs the AppImage in a disposable Minimal guest, creates the missing `~/Apps` directory if needed, and restarts FlipCTL so it can discover the application. It launches the app, presses simulated controls, and saves screenshots and logs in `out/flipper-emu`. The utility downloads an official OS image on first use. Pass an explicit build number as shown to reproduce the validation against build 2517. [Pinned emulator documentation](https://github.com/VSHT3/flipper-one-emu/tree/86bc387a31742b2e772a4c62bc2f53708914b9ef)

### Test guest audio output

With PipeWire or PulseAudio running on the Ubuntu host, install `pulseaudio-utils` for `pactl` and `parec`. The development workspace also has local copies. From the repository root run:

```sh
scripts/flipper-emu smoke-audio out/holding-pattern-aarch64.fap.AppImage 2517
```

This boots a disposable Minimal guest, installs Holding Pattern and connects the guest sound server after FlipCTL starts. A private host sink receives the stream. The test captures five seconds of playback, pauses with the first soft key, waits for effects to decay, records three seconds and resumes for another five. Inspect `out/guest-audio/levels.json` for per-side RMS and peak values. Play `out/guest-audio/playing.wav` to hear the capture.

### Interactive simulator

After setting up the pinned upstreams, cross toolchain and emulator prerequisites, run `just playtest`. It builds the ARM64 AppImage, boots the persistent `holding-pattern-playtest` instance with 2 GiB RAM and four virtual CPUs, installs the application, verifies that FlipCTL reads the touchpad, connects guest audio and opens the remote view. Click the device frame’s buttons and slide across its pad. A second invocation while the app is running reopens its viewer. To install a newer build, stop the session first.

Run `just playtest-stop` to shut down and verify the named instance. Its disk retains projects and recordings between sessions. For a separate test disk or a terminal-only session, first build the package, then run `scripts/flipper-emu playtest NAME none`. Use the printed local URL to open the viewer, then `scripts/flipper-emu stop -n NAME` and `scripts/flipper-emu status` to verify shutdown.

## Known limits

- The desktop and Flipper builds share a custom Slint page with the official key mapping. FlipCTL status widgets and theme assets are outside this proof of concept. The Flipper host path uses the documented Wayland surface and `FLIPCTL_SOCKET` lifecycle API.
- Host audio requires a 48 kHz stereo ALSA output. The development host’s physical output route was verified through PipeWire. The Flipper One’s onboard output, mixer behavior, and latency still require hardware testing.
- The community emulator forwards audio through PipeWire or PulseAudio. The UI smoke run disables audio forwarding. The separate audio smoke test measures guest-to-host output. The app shows **Audio unavailable** when it cannot open a backend. The Flipper One headphone jack and onboard codec require physical testing.
- Physical GPIO and CV adapters and device-to-device Link still need hardware verification. [Outstanding MVP milestones](../BACKLOG.MD#what-still-gates-mvp)

## Just commands

Install Ubuntu's `just` package and use `just --list` at the repository root. This workspace also has a copy at `.local/sysroot/usr/bin/just`. After the README host prerequisites are installed, `just setup` fetches locked dependencies and checks the native workspace. Use `just dev` for the enlarged desktop instrument, `just sim` for native panel resolution, and `just emu` to start Flipper OS build 2517. The emulator recipe boots the OS. The package installation and launch smoke test is documented above.

## Build the source and binary release

Use `scripts/verify-release /path/to/releases` from the matching checkout to recheck a locally built release pair and its SHA-256 sidecars. The command needs Python 3.11+, the pinned Rust toolchain, GNU tar, zstd, unsquashfs and temporary space for the expanded source archive. It resolves Cargo’s ARM64 graph offline using the released vendor tree and an empty Cargo cache, then compares expected notices with files extracted from the AppImage. It also checks the application sources, factory content, icon and pinned runtime source archives. `just release` runs this check after packaging.

From a development checkout, run `scripts/upstreams` once and then `just release`. Distribute the ARM64 AppImage, `holding-pattern-source.tar.zst` and their two SHA-256 files together. The archive includes the workspace, UI, factory projects, packaging icon, lockfiles, build scripts and vendored Cargo packages. The six static library source tarballs in `packaging/runtime-deps/` match the libfuse and squashfuse downloads in the runtime build recipe and the musl, zlib, zstd and mimalloc source digests in the pinned Alpine recipes. It includes the FlipCTL staging files at the revision in `upstream.lock` and the tagged source and build recipes for the type-2 runtime embedded at the front of the AppImage.

To rebuild the instrument, install the Rust 1.92.0 host toolchain with the AArch64 GNU target, native build prerequisites and the ARM64 linker and ALSA headers described above. With those tools installed, extract the archive into an empty directory and run:

```sh
sha256sum --check holding-pattern-source.tar.zst.sha256
tar --zstd -xf holding-pattern-source.tar.zst
cd holding-pattern-source
CARGO_NET_OFFLINE=true scripts/cross flipper
```

For a complete AppImage, run `scripts/package` in the extracted directory. The packaging step uses the builder-architecture appimagetool and ARM64 runtime listed in `packaging/flipctl/tools/appimage/tools.lock`. For disconnected operation, stage those two verified binaries in `.local/appimage-tools/` before running the command. System compilers, ALSA, the packer and prebuilt runtime are build prerequisites. The runtime’s separate from-source build uses its own toolchain and external C libraries as listed in `packaging/type2-runtime/scripts/`.

## Development checks on Ubuntu

After the ordinary host setup, run `just setup-tools` to install the pinned x86-64 Linux tools under `.local/dev-tools`. The installer checks each release archive against its SHA-256 and uses Cargo’s locked installation for flamegraph. These tools run on the development machine.

| Command | Result |
| --- | --- |
| `just nextest` | Run the workspace tests in separate processes, followed by Cargo’s documentation tests. |
| `just audit` | Check the entire lockfile against the current RustSec database. Review advisories and maintenance warnings in the output. |
| `just deny` | Check license choices and registry or Git origins for the desktop and Flipper feature sets. |
| `just about` | Write the ARM64 license inventory to `out/arm64-licenses.json`. The AppImage packaging step separately copies actual notices. |
| `just flamegraph` | Sample the headless four-through-eight-voice DSP benchmark and write `out/engine-flamegraph.svg`. The Linux host needs perf and access to software CPU-clock events. |

## MIDI in the Flipper OS emulator

Build 2517 Minimal ships with the ALSA sequencer disabled. For a MIDI test on the development workstation, boot a named emulator and run `scripts/emu-midi INSTANCE` before launching Holding Pattern. The helper uses the two matching sequencer modules built under `.local/midi-kernel-2517/src` on this workstation. They stay loaded until the guest shuts down. Set the guest app’s `midi-in.txt` to `virtual`, launch the app and use `aplaymidi -l` inside the guest to find **Holding Pattern controls**. The emulator’s audio tunnel carries stereo playback. MIDI senders for this test run inside the guest.

On a clean workstation, the stock kernel configuration is available at `/boot/config-$(uname -r)` inside the guest. Build the two modules from the matching Flipper Linux source using the sequence below. Run it in a freshly extracted kernel tree, with an ARM64 GCC 14.2 cross toolchain, binutils, Flex, Bison, bc and the host kernel-build dependencies installed. Copy the guest configuration to `.config` first. These release and source identifiers are for build 2517. [Flipper kernel revision](https://github.com/flipperdevices/flipper-linux-kernel/tree/3f22a88c3dccd87f0a30da4a751df5123e8819f4)

```sh
export ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- LOCALVERSION=-g3f22a88c3dcc
scripts/config -m SND_SEQUENCER -d SND_SEQ_UMP
make olddefconfig
make -j8 modules_prepare
test "$(cat include/config/kernel.release)" = 7.4.0-rc5-g3f22a88c3dcc
make -j8 KBUILD_MODPOST_WARN=1 sound/core/snd-seq-device.ko sound/core/seq/snd-seq.ko
```

From the Holding Pattern checkout, run `scripts/emu-midi INSTANCE /path/to/built/kernel`. The stock 2517 kernel disables module version CRCs. Its module loader resolves the modules’ symbols against the running kernel. Test evidence distinguishes this MIDI-enabled guest from the unmodified image and physical hardware.

### Compare the UI release fixtures

From the source root, run the built panel against Blank, Detroit Techno, a version 1 save and a 128-step bass phrase. Use a new output directory for each run. The runner uses temporary project storage, exports each loaded project, renders twenty seconds at seed 3576 from each version and compares the two WAVs byte for byte.

```sh
scripts/ui-baseline "$PWD/target/release/holding-pattern" out/ui-baseline-native
(cd out/ui-baseline-native && sha256sum -c ../../docs/ui-fixtures/expected.sha256)
```

On Flipper OS, copy the fixture directories and runner with the same relative paths. Set `APPIMAGE_EXTRACT_AND_RUN=1` and `FLIPCTL_HOSTED=1` and pass the installed AppImage as the executable. The same reference manifest applies on both targets. [Visual comparison](UI-alignment.md)
