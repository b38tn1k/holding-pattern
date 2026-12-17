# Flipper One hardware reference for Holding Pattern

Flipper One is a handheld ARM Linux computer. The Rockchip RK3576 runs Linux and user applications, including Holding Pattern. A separate Raspberry Pi RP2350 microcontroller drives the built-in LCD, reads the physical buttons, and manages power and boot controls. For this project, the ARM64 AppImage is the deployment target. Panel input and drawing go through the Linux FlipCTL and Wayland interfaces. [Flipper One product overview](https://flipper.net/pages/flipper-one) · [Project deployment guide](docs/Development.md)

## Designing for the built-in panel

| Hardware | Implication for Holding Pattern |
| --- | --- |
| 256 × 144 LCD with 64 grayscale levels | Test at native resolution. Show the selected step, pitch or rest, and active control using text and contrast. |
| Four directions and center OK, a separate Back button, and five app buttons below the screen | Make every essential editing action reachable with buttons. Align the five on-screen action labels with their physical buttons and update the labels when the view changes. |
| Touchpad with haptic feedback | Keep button navigation available. Verify the Linux input events on a device before depending on continuous XY gestures. |
| 3.5 mm TRRS jack with stereo output and microphone input | Use stereo headphones for the device playback check. The instrument targets 48 kHz. Check the negotiated audio format, routing, and underruns during live edits. |
| Internal storage and a microSD slot | Keep the ordinary save and restart workflow on internal storage. Treat removable storage as an optional transfer path. |

The hardware details above come from Flipper’s development specifications and may change. The interface and audio checks are project engineering decisions. [Pinned Flipper One technical specifications](https://github.com/flipperdevices/flipperone-docs/blob/f7275caea785f18f3e06afcb2ba3f754d1f1afd0/docs/general/Tech-Specs.md)

## Touchpad input on Linux

The hosted app opens the Linux input device named `Flipper One Touchpad` itself. FlipCTL’s reader locates its event node by the device name in sysfs. It assembles the absolute `ABS_X` and `ABS_Y` axes and the `BTN_TOUCH` contact state on each `SYN_REPORT`. These coordinates describe a pad beside the display. The emulator can create the same named device through uinput and send move, lift, tap and swipe reports. Hardware calibration, feel and latency still require the device. [FlipCTL application contract](https://github.com/flipperdevices/flipctl-slint/blob/ada2dfaab0c713d9244a52727b3012cfc4938e88/docs/apps.md) · [FlipCTL input reader](https://github.com/flipperdevices/flipctl-slint/blob/ada2dfaab0c713d9244a52727b3012cfc4938e88/crates/flipper-ui/src/evdev.rs) · [Emulator input devices](https://github.com/VSHT3/flipper-one-emu/blob/86bc387a31742b2e772a4c62bc2f53708914b9ef/sim/input)

## Testing the instrument

From the repository root, run `scripts/run-desktop 1` to try the panel at its native size. Press Enter to open the bass editor, Left or Right to select a step, Up or Down to change pitch, and B to save. Close and relaunch to check recall. [Development guide](docs/Development.md)

The Flipper OS emulator exercises the ARM64 package, app lifecycle, panel layout, and simulated button events. The UI smoke test runs with audio forwarding disabled. A separate playback test captures the ARM64 app’s stereo output on the host through the emulator’s PipeWire tunnel. Headphone routing, touchpad behavior, and sustained audio performance on a physical Flipper One still need device measurements. [Verification record](docs/Verification.md)

### Measure the installed AppImage

Copy `scripts/device-audio-check` to the Flipper, close the panel, connect headphones and run the following in a device shell. The script creates a fresh results directory. It records the installed image hash, kernel, storage capacity, audio route, input device inventory and available thermal readings alongside separate eight-second playback logs for 4, 8 and 16 voices. Use the `emulator` argument for guest rehearsals. A thermal file containing only the header means the kernel exposed no readable thermal zones.

```sh
sh device-audio-check hardware
```

Keep the image hash, kernel version, output route and callback summaries with the measurements. In the running panel, open **Project / settings → Audio buffer → OK: Stats**. Record the buffer size, mean and maximum callback times, and underrun and late callback counts before and after the performance. The counters cover the current app session. Check stereo output by ear. Compare underruns and over-budget callbacks at each voice count, then repeat the intended workload through the panel while editing and recalling scenes. The shell invocation was exercised in Flipper OS 2517. [Emulator benchmark](docs/Verification.md#running-the-packaged-voice-benchmark)

### Finish the physical acceptance run

Use the same installed image throughout. Keep the device report, OS build, project exports, recordings and before/after Stats readings together. Note the headphones, storage medium, adapter models and Link peer used. Each row below corresponds to an open milestone in [the backlog](BACKLOG.MD#what-still-gates-mvp).

| Run | What to exercise on the device | Evidence to retain |
| --- | --- | --- |
| Start from Blank | Enter kick and bass, change a bass note and model while the kick plays, save, restart and reopen. Visit all eight views using the physical controls. | Note any unreachable action or clipped label. Compare the saved notes, model, tempo and channel assignments after restart. |
| Touch and gestures | Map X and Y to two audible destinations, touch and lift, record a sweep and recall it against the beat. | Record the input values at contact and release, audible changes, loop length and phase across two repeats. |
| Sustained performance | Run Berlin School and Detroit, capture a phrase, edit it, and recall scenes. During a continuous 30-minute performance, switch between Plaits and samples, change the mix and try polyphonic parts. | Record the buffer, voice count, starting and ending Stats, thermal readings during the run and any audible dropouts. Use these measurements to select the sustainable configuration. |
| Both recorders | Record the master and the musical take separately, then together. Reopen the project and render the event take. On disposable test storage, repeat the full-volume and interruption cases. | Keep both recordings, frame counts, peaks and hashes of previously saved files. Check error feedback, integrity and successful recording after recovery. [Storage test details](docs/Verification.md#recording-on-a-full-volume) |
| External control | Exercise each available physical MIDI, GPIO and CV/gate adapter in both supported directions. Verify a mapped parameter, note, gate and clock with an independent sender or receiver. | Record the adapter, ports, calibration, sent and observed values and clock timing. Identify unimplemented or unavailable paths individually. |
| Link | Join the same session from a second peer over Wi-Fi. Change tempo from each end, compare beat phase, then disconnect and continue locally. Repeat over a Bluetooth IP network. | Record the peer, network, both tempo edits, observed phase and behavior on disconnection. |
