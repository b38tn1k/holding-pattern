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

## Testing the instrument

From the repository root, run `scripts/run-desktop 1` to try the panel at its native size. Press Enter to open the bass editor, Left or Right to select a step, Up or Down to change pitch, and B to save. Close and relaunch to check recall. [Development guide](docs/Development.md)

The Flipper OS emulator exercises the ARM64 package, app lifecycle, panel layout, and simulated button events. The UI smoke test runs with audio forwarding disabled. A separate playback test captures the ARM64 app’s stereo output on the host through the emulator’s PipeWire tunnel. Headphone routing, touchpad behavior, and sustained audio performance on a physical Flipper One still need device measurements. [Verification record](docs/Verification.md)
