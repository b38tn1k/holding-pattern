"""Measure only the disposable PulseAudio sink used by flipper-emu smoke-audio."""
import json
import math
import os
from pathlib import Path
import select
import struct
import subprocess
import sys
import time
import wave


def capture(monitor, path, seconds):
    rate = 48000
    remaining = seconds * rate * 4
    chunks = []
    with subprocess.Popen(
        ["parec", "--raw", "--device=" + monitor, "--format=s16le", "--channels=2", "--rate=48000"],
        stdout=subprocess.PIPE,
    ) as recorder:
        deadline = time.monotonic() + seconds + 15
        try:
            while remaining:
                timeout = max(0, deadline - time.monotonic())
                if not select.select([recorder.stdout], [], [], timeout)[0]:
                    raise TimeoutError("Timed out recording " + monitor)
                chunk = os.read(recorder.stdout.fileno(), min(65536, remaining))
                if not chunk:
                    raise RuntimeError("Monitor closed during capture")
                chunks.append(chunk)
                remaining -= len(chunk)
        finally:
            recorder.terminate()
    pcm = b"".join(chunks)
    with wave.open(str(path), "wb") as wav:
        wav.setparams((2, 2, rate, 0, "NONE", ""))
        wav.writeframes(pcm)
    power = [0, 0]
    peak = [0, 0]
    for frame in struct.iter_unpack("<hh", pcm):
        for side, sample in enumerate(frame):
            power[side] += sample * sample
            peak[side] = max(peak[side], abs(sample))
    return {
        "rms": [math.sqrt(p / (rate * seconds)) / 32768 for p in power],
        "peak": [p / 32768 for p in peak],
    }


def main():
    emulator, instance, sink, folder = sys.argv[1:]
    levels = {}
    for state, seconds in [("playing", 5), ("paused", 3), ("resumed", 5)]:
        if state != "playing":
            subprocess.run([emulator, "press", "-n", instance, "esc"], check=True)
        time.sleep(5 if state == "paused" else 2)
        levels[state] = capture(sink + ".monitor", Path(folder) / (state + ".wav"), seconds)
    result = json.dumps(levels, indent=2)
    (Path(folder) / "levels.json").write_text(result + "\n")
    print(result)
    for state in ("playing", "resumed"):
        if min(levels[state]["rms"]) <= 0.001:
            raise SystemExit("Missing stereo output while " + state)
    if max(levels["paused"]["rms"]) >= 0.0002:
        raise SystemExit("Signal remained after pausing and waiting for effect tails")


if __name__ == "__main__":
    main()
