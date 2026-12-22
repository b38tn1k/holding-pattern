# Holding Pattern backlog status

Updated December 21, 2026 at 08:52 PM EST. **Paused at the maintainer’s request after the performance UX build.** **16 of 26 MVP milestones are complete.** Nine await a physical Flipper One. The final UI review follows device-driven changes. [Open gates](BACKLOG.MD#what-still-gates-mvp)

Jam and Omnichord can capture a new loop per track, stop or join it at song phase, recall earlier variations and cycle scenes. Track setup offers assignable Y, a second destination, endpoints, curves, Y-only recording and launch timing. The ARM64 guest recorded a third bass variation while retaining the first two. Restart restored the loop bank and scene chain. All 292 tests passed. Native playback reported zero underruns and deadline misses. Both test guests are stopped. [Controls](docs/OVERVIEW.md#play-from-the-front-panel) · [Verification](docs/Verification.md#performance-loop-workflow)

| Area | Complete |
| --- | ---: |
| P0 · Compose, play and recover an ensemble | 7 / 11 |
| P1 · Transform, arrange and record | 5 / 6 |
| P2 · Additional interfaces | 1 / 3 |
| P3 · UI/UX and playability | 1 / 2 |
| Engineering and release evidence | 2 / 4 |

**Handoff.** On resumption, run `scripts/run-desktop` for the first-player bass A/B trial. Watch whether the player finds PTT, distinguishes Stop loop from Pause, and brings A back mid-bar. Record the result before changing the button layout. Physical reach, touch feel, sustained load and latency remain open until a Flipper One is available. [Performance design and open questions](docs/Performance-UX-plan.md#implementation-handoff)
