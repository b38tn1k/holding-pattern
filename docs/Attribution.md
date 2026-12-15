# Licenses and attribution

Holding Pattern is licensed under GPL-3.0-only. Its Slint dependencies are used under Slint's GPL-3.0-only option. No paid SDK, network service, or proprietary license is required by the app.

## UI and UX inspiration

Thanks to the team at Propellerhead Software for **Figure**. Its play pads let a musician shape a phrase with a finger while the beat keeps playing. That immediacy inspired Holding Pattern’s approach to editing and performing on a small screen. [Propellerhead’s original Figure announcement](https://www.reasonstudios.com/press/propellerhead-figure-puts-great-sound-at-anyones-fingertips)

## Software components

| Component | License used | Attribution | Source repository |
| --- | --- | --- | --- |
| Slint 1.17.0 and associated Slint crates | GPL-3.0-only | SixtyFPS GmbH and Slint contributors | [Slint](https://github.com/slint-ui/slint) |
| Plaits Rust port, pinned Git revision | MIT | Oliver Rockstedt, port author. Emilie Gillet, original Mutable Instruments Plaits author. Preserve the upstream notices in the corresponding source, including individual DSP and resource credits. [License](Plaits-LICENSE.txt) | [Rust port](https://github.com/sourcebox/mi-plaits-dsp-rs/tree/d615458aab7239eee544811de8d76ae7ac6b07db) · [Original Plaits DSP](https://github.com/pichenettes/eurorack/tree/f4cfa7697095a28d292bff758beb51deb49b5a86/plaits) |
| Enigma shift register adaptation | MIT | Jason Justian (chysn), Beize Maze, copyright 2018. [License](Ornament-Crime-Enigma-LICENSE.txt) | [Hemisphere Suite](https://github.com/Chysn/O_C-HemisphereSuite/tree/893deeb27ecacddad638ff9180f244a411623e35) |
| FunDSP 0.23.0 | MIT (upstream also offers Apache-2.0) | Sami Perttu and FunDSP contributors | [FunDSP](https://github.com/SamiPerttu/fundsp) |
| CPAL 0.17.3 | Apache-2.0 | RustAudio CPAL contributors | [CPAL](https://github.com/RustAudio/cpal) |
| Ableton Link 4.1.1 | GPL-2.0-or-later | Ableton AG, Berlin. Supplies session tempo, beat phase and peer discovery. [License](Ableton-Link-LICENSE.txt) | [Ableton Link](https://github.com/Ableton/link/tree/5ba907ae027a8c2ec8824463e37296dcefc5e9be) |
| Standalone Asio | BSL-1.0 | Christopher M. Kohlhoff and contributors. Provides networking for the Link SDK. [License](Asio-LICENSE.txt) | [Asio](https://github.com/chriskohlhoff/asio/tree/8806a6803cde7054c3049d3666d3ec36786568c5) |
| evdev 0.13.2 | MIT (upstream also offers Apache-2.0) | Corey Richardson and the evdev contributors. Reads absolute coordinates and contact reports from the Flipper touchpad. | [Rust evdev](https://github.com/cmr/evdev) |
| midir 0.11.2 | MIT | Patrick Reisert and the RtMidi contributors. Provides Linux MIDI port discovery and ALSA sequencer connections. | [midir](https://github.com/Boddlnagg/midir) |
| Hound 3.5.1 | Apache-2.0 | Ruud van Asseldonk and Hound contributors | [Hound](https://github.com/ruuda/hound) |

The Enigma adaptation takes only the licensed feedback step from `TuringMachineState::Advance`. It uses an eight-bit register and keeps the project's seeded probability and freeze state in its own sequencing code. The Euclidean test uses modular pulse distribution, following the musical rhythm description by Godfried Toussaint. The nearest-scale quantizer is original Rust code. O&C schematics, PCB files, fonts, documentation, and firmware drivers are absent from the application. [O&C licensing](https://ornament-and-cri.me/licensing/) · [Enigma source at the pinned revision](https://github.com/Chysn/O_C-HemisphereSuite/blob/893deeb27ecacddad638ff9180f244a411623e35/software/o_c_REV/enigma/TuringMachineState.h) · [The Euclidean Algorithm Generates Traditional Musical Rhythms](https://cgm.cs.mcgill.ca/~godfried/publications/banff.pdf)

The six factory project files are original Holding Pattern compositions and settings under the project’s GPL-3.0-only license. Their audio is synthesized by the instrument.

Run `scripts/license-audit` for the locked native package inventory or `scripts/license-audit aarch64-unknown-linux-gnu` for the device configuration. Both include build and normal dependencies and fail on expressions outside the reviewed set. The AppDir tooling also collects the selected runtime crates' notices and source locations. For crates whose published archive omits its repository-level terms, the build includes the upstream notice at the commit recorded by Cargo. [Supplemental notice inventory](../packaging/crate-notices/sources.tsv) When distributing a binary, accompany it with the corresponding application and dependency source, including build scripts, lockfiles, and complete upstream notices, under the applicable licenses. The workspace-local Git checkouts contain materials with separate and sometimes undisclosed terms. Keep those checkouts outside the application release.

The AppImage begins with the upstream ARM64 type-2 runtime from release 20251108. Its embedded version identifies commit `dd6cebe`. The source archive carries its upstream source, patches and build scripts. Its MIT notice enumerates musl, libfuse, squashfuse, libzstd and zlib. Its linker command also uses mimalloc. The archive includes the upstream sources for [libfuse 3.15.0](https://github.com/libfuse/libfuse), [squashfuse 0.5.2](https://github.com/vasi/squashfuse), [musl 1.2.5](https://git.musl-libc.org/cgit/musl/), [zstd 1.5.6](https://github.com/facebook/zstd), [zlib 1.3.1](https://github.com/madler/zlib) and [mimalloc 2.1.7](https://github.com/microsoft/mimalloc). Their notices accompany the packaged executable. The Rust dependency audit covers a different part of the package. [Runtime notice](AppImage-runtime-LICENSE.txt) · [Pinned runtime sources](https://github.com/AppImage/type2-runtime/tree/dd6cebedcbddde9c82f89b011e8e1d40b6e43868)

The four percussion and electronic one-shots are original Holding Pattern synthesis code under GPL-3.0-only. Kick and Zap use swept sine oscillators. Snare and Closed hat mix a sine with seeded, high-pass-filtered noise. The engine generates each clip at 48 kHz when requested.

## OSC messaging

The panel uses rosc 0.11.4 for decoding OSC parameter messages. The upstream crate offers MIT or Apache-2.0 licensing. The release bundles both notices and the locked source. [rosc repository](https://github.com/klingtnet/rosc)

The optional local editor uses Axum 0.8.9 for HTTP routing and Tokio 1.54.1 for its dedicated networking thread. Both are pinned in Cargo.lock and licensed under MIT. The AppImage carries their license texts and the source release includes their sources. [Axum](https://github.com/tokio-rs/axum) · [Tokio](https://github.com/tokio-rs/tokio)

The Axum router includes matchit 0.8.4 under MIT and BSD-3-Clause. Its two upstream notices are distributed together as LICENSE and LICENSE.httprouter. [matchit](https://github.com/ibraheemdev/matchit)
