# /// script
# requires-python = ">=3.10"
# dependencies = ["numpy"]
# ///
"""Cuts the two pieces that the website mixes out of the tracks of `music.py`, and measures their waves.

uv run demo/excerpts.py <folder of music.py>        needs ffmpeg
"""
import json, subprocess, sys
from pathlib import Path
import numpy as np

SITE = Path(__file__).parent.parent / "site"
BAR = 60 / 128 * 4
RATE = 11025
STEPS_A_BAR = 24
# name, title, first and last 8 bars
PIECES = [("a", "Night Bus North", 12, 16), ("b", "Second Sunrise", 0, 6)]

waves = {}
for name, title, first, last in PIECES:
    file = next(Path(sys.argv[1]).rglob(f"*{title}.*"))
    cut = ["-ss", str(first * 8 * BAR), "-t", str((last - first) * 8 * BAR), "-i", str(file)]
    subprocess.run(["ffmpeg", "-v", "error", "-y", *cut, "-map", "0:a", "-map_metadata", "-1", "-b:a", "112k", str(SITE / f"{name}.mp3")], check=True)
    raw = subprocess.run(["ffmpeg", "-v", "error", *cut, "-ac", "1", "-ar", str(RATE), "-f", "f32le", "-"], capture_output=True, check=True).stdout
    x = np.frombuffer(raw, np.float32)
    spectrum = np.fft.rfft(x)
    hertz = np.fft.rfftfreq(len(x), 1 / RATE)
    steps = (last - first) * 8 * STEPS_A_BAR
    bands = []
    for low, high in [(0, 180), (180, 2200), (2200, RATE)]:
        band = np.abs(np.fft.irfft(np.where((hertz >= low) & (hertz < high), spectrum, 0), len(x)))
        bands.append(np.array([part.max() for part in np.array_split(band, steps)]))
    # Each band by its own loudest place, as in the app
    waves[name] = ["".join(chr(35 + int(v)) for v in np.round(band / band.max() * 60)) for band in bands]
(SITE / "waves.json").write_text(json.dumps(waves))
