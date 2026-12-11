# Environment and deployment

## Host setup performed

The workspace was empty and its exposed `.git` directory did not contain repository metadata. Development ran on Ubuntu 24.04.5 LTS, x86-64, with approximately 691 GiB of free storage at discovery. GCC, pkg-config, ALSA utilities, and Python were present. Rust and QEMU user emulation were installed locally in the workspace. System packages and apt configuration were left untouched.

- `.local/cargo` and `.local/rustup` contain the Cargo cache, Rust 1.92.0, rustfmt, clippy, and the AArch64 Rust standard library.
- `.local/debs` and `.local/sysroot` hold Ubuntu ALSA development metadata for x86-64, the GCC 13 ARM64 compiler and glibc 2.39 sysroot, and QEMU user mode. `scripts/cargo-local` points the linker at the host's existing versioned ALSA runtime when building with the extracted native package.
- The deployment follow-up added Ubuntu ARM64 ALSA 1.2.11-1ubuntu0.6 to `.local/sysroot` and extracted Ubuntu QEMU system, AArch64 UEFI, btrfs tools, and PulseAudio utilities into `.local/emulator-tools`. The cross and emulator scripts detect both sets automatically. The emulator wrapper points a workspace-local copy of the pinned tool at the extracted UEFI firmware.
- `.local/upstream` has the 17 pinned checkouts. Re-run `scripts/upstreams` to populate these from a fresh checkout. The checkouts serve as references except for the Plaits revision Cargo fetches and the tools invoked by the package and emulator scripts.
- Build outputs live in `target/`. The demo WAV and packaging outputs belong in `out/`.

On a normal Ubuntu host, use the [Ubuntu setup prerequisites](OVERVIEW.md#run-on-ubuntu-2404) and the standard apt packages for the cross compiler and QEMU. Project scripts acquire no root privileges. Cargo dependencies are locked in `Cargo.lock` and Git checkouts in `upstream.lock`.

## ARM64

Use a GNU ARM64 compiler and an ARM64 ALSA development package. On Ubuntu, configure arm64 apt sources on `ports.ubuntu.com` for Noble before installing the foreign-architecture package. Keep the existing amd64 apt sources restricted to amd64. A sysroot with ARM64 ALSA is also supported.

```sh
sudo apt install gcc-aarch64-linux-gnu libc6-dev-arm64-cross qemu-user-static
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

For interactive playback in a running emulator with the AppImage installed, connect the guest to your default host output and launch the app:

```sh
scripts/flipper-emu audio on
scripts/flipper-emu apps run 'Holding Pattern'
```

For a named guest, add `-n NAME` after `audio` or `apps`. The first soft key toggles playback. A remote browser session controls the panel while the emulator host plays the sound.

## Known limits

- The desktop and Flipper builds share a custom Slint page with the official key mapping. FlipCTL status widgets and theme assets are outside this proof of concept. The Flipper host path uses the documented Wayland surface and `FLIPCTL_SOCKET` lifecycle API.
- Host audio requires a 48 kHz stereo ALSA output. The development host’s physical output route was verified through PipeWire. The Flipper One’s onboard output, mixer behavior, and latency still require hardware testing.
- The community emulator forwards audio through PipeWire or PulseAudio. The UI smoke run disables audio forwarding. The separate audio smoke test measures guest-to-host output. The app shows **Audio unavailable** when it cannot open a backend. The Flipper One headphone jack and onboard codec require physical testing.
- Pattern storage, full arrangement editing and morphing, support for sample-rate conversion, and external control extensions are future instrument work.

## Just commands

Install Ubuntu's `just` package and use `just --list` at the repository root. This workspace also has a copy at `.local/sysroot/usr/bin/just`. After the README host prerequisites are installed, `just setup` fetches locked dependencies and checks the native workspace. Use `just dev` for the enlarged desktop instrument, `just sim` for native panel resolution, and `just emu` to start Flipper OS build 2517. The emulator recipe boots the OS. The package installation and launch smoke test is documented above.

## Build the source and binary release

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
