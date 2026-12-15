# Holding Pattern contributor guide

Holding Pattern is a standalone composition and live performance instrument for Flipper One. Use the [V1 product and engineering specification](<Flipper One - V1 Product and Engineering Specification.pdf>) for product behavior, [BACKLOG.MD](BACKLOG.MD) for implementation order, and [Verification.md](docs/Verification.md) for evidence of what works today. The work package on PDF pages 34–37 describes the initial foundation. Section 28 defines completion of the instrument.

The [UI and UX design brief](<Flipper One Vibes - UI and UX Design Brief.pdf>) describes the post-V1 performance surface. Pages 11–12 call for documenting the landed V1 controls and testing equivalent access before remapping them. Use the [Figure reference](<Figure UI and UX Specification.pdf>) for the off-beat gesture example. Preserve working project files and panel shortcuts as V1 evidence for that handoff.

Keep [docs/OVERVIEW.md](docs/OVERVIEW.md) current when setup, controls, workflows, or release instructions change. Keep detailed usage documentation there and preserve the maintainer’s edits to the public README.

## Where changes belong

Consult the [Flipper One hardware reference](<Flipper ET.MD>) when changing panel navigation, display layout, audio routing, storage, or device tests.

| Path | Responsibility |
| --- | --- |
| `crates/music` | Transport, deterministic musical events, ensemble behavior, and performance state. Put musical rules here so native, headless, and device execution agree. |
| `crates/engine` | Plaits voices, DSP blocks, stereo mixing, and effects. Keep channel identity independent of voice allocation as the engine grows. |
| `crates/panel` | Slint UI, simulated physical controls, FlipCTL lifecycle, CPAL output, and CLI entry points. Translate input into musical commands here. |
| `scripts`, `packaging` | Host tooling, cross-compilation, AppImage creation, notices, and guest validation. |
| `docs`, `upstream.lock`, `Cargo.lock` | Architecture, observed results, attribution, and dependency pins. |

The appendix’s expanded crate tree is a proposed architecture. Introduce modules or crates as their responsibilities become concrete. Build extensions as registered Rust modules behind shared parameter, event, and state interfaces.

## Musical and real-time contracts

- Give each essential action a path through the Flipper’s physical controls and 256 × 144 grayscale display. A disconnected performer must be able to create, edit, save, and play an ensemble. Keep browser, mouse, MIDI, OSC, GPIO, and CV/gate optional.
- Keep the audio sample clock authoritative. Timestamp musical events and apply edits at safe block or musical boundaries. Navigation, saving, and preparing a new sound must allow the current ensemble to keep playing.
- Preallocate DSP resources. Bound callback work and communication. Keep allocation, blocking locks, file or network access, logging, and dynamic resource loading off the audio thread. Use snapshots for current parameter values and bounded, ordered delivery for events whose order matters.
- Preserve reproducibility from a seed and ordered inputs. Give the performer a way to capture a good result, freeze it, and recover the original after a transformation.
- Target stereo 48 kHz with float32 processing, eight configurable instrument channels, and at least four simultaneous Plaits instances. Measure real hardware before setting final voice limits or latency guarantees.
- Reuse the Rust Plaits port, FunDSP, CPAL, and individually audited O&C algorithms. Check file-level licenses for code and assets, retain original notices, and keep distribution compatible with GPL-3.0-only. See [Attribution.md](docs/Attribution.md).

## Verification by change

Run commands from the repository root. Use the existing script entry points. The appendix’s proposed Just tasks are tracked in the backlog.

| Change | Check |
| --- | --- |
| Rust code or dependency graph | Run `scripts/check` for formatting, workspace tests, Clippy, and native and ARM64 license policies. |
| Musical behavior or DSP | Exercise fixed seeds with `target/release/holding-pattern --render out/ensemble.wav 16 3576` after `scripts/cargo-local build --locked --release`. Check events, output, and callback allocation as appropriate. |
| Live audio or physical controls | Use `scripts/run-desktop 1` for native-resolution interaction. Measure hardware-backed callbacks with `target/release/holding-pattern --play 8 3576`. |
| Deployment or lifecycle | Run `scripts/package` and `scripts/flipper-emu smoke out/holding-pattern-aarch64.fap.AppImage 2517`. Check the final panel capture and FlipCTL log. |
| New upstream material | Check its pinned revision and redistribution terms, refresh notices, and run `scripts/license-audit` for both targets. |

Record the target, configuration, and observed result when updating verification evidence. Desktop hardware playback, QEMU guest UI execution, and measurements on a physical Flipper answer different questions. Keep generated artifacts under `out/` and local toolchains and upstream checkouts under `.local/`.

Track the name of each QEMU instance you start for testing. When testing ends, including after a failure or interruption, shut down each of those instances with `scripts/flipper-emu stop -n <name>`. Run `scripts/flipper-emu status` and confirm each one is stopped before handing off. For QEMU launched directly, track its PID and verify that the process has exited. Limit cleanup to instances you started.

## Backlog status

Whenever a feature ships, update BACKLOG.MD and replace the entire contents of STATUS.MD with the current backlog report. Recount milestones from BACKLOG.MD, name the latest shipped change and its verification targets, and identify remaining work. Include the local update time. During active implementation, refresh the same report when a meaningful verification result changes what remains. Keep historical reports out of STATUS.MD. Put detailed test evidence in docs/Verification.md.


For the current V1 backlog run, check the account’s seven-day Codex usage before each work batch and after long runs. At 40% remaining or lower, stop starting feature work, reach the nearest safe stopping point, rewrite STATUS.MD with verified progress, outstanding checks and the next concrete action, then pause the goal and hand it back to the user. Preserve the remaining allowance and leave weekly resets to the user.
