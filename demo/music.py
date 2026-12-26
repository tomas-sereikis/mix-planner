# /// script
# requires-python = ">=3.10"
# dependencies = ["numpy", "pillow"]
# ///
"""Makes a small library of made-up tracks for the pictures and the film of the README: nobody's music is shown.

uv run demo/music.py <folder>        needs ffmpeg
"""
import subprocess, sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

RATE = 44100
NOTES = {n: i for i, n in enumerate("C C# D D# E F F# G G# A A# B".split())}
# folder, artist, title, key, bpm, year, colours, form: a letter for every 32 beats
TRACKS = [
    ("Warm up", "Low Tide", "Harbour Lights", "Am", 126, 2025, "#ff8a5b #3a1c71", "ikkbppbDDbbko"),
    ("Warm up", "Mira Holt", "Paper Boats", "Em", 126, 2024, "#56ccf2 #1b2a6b", "ikbbppuDDDbko"),
    ("Warm up", "Fern & Wire", "Slow Orbit", "Dm", 125, 2026, "#a8e063 #10403b", "iikbbpDDbbkoo"),
    ("Peak", "Kestrel", "Night Bus North", "Am", 128, 2026, "#f7ff00 #db36a4", "ikbbpuDDDDpuDDko"),
    ("Peak", "Volta Kid", "Copper Rain", "Em", 128, 2025, "#ff512f #1a0a2e", "ikkbpuDDDbpuDDko"),
    ("Peak", "Anna Velk", "Static Bloom", "Am", 129, 2026, "#00f5a0 #0b1f4d", "ikbbppuDDDDbko"),
    ("Peak", "Kestrel", "Second Sunrise", "C", 128, 2025, "#ffd200 #c0392b", "ikbpuDDDbpuDDko"),
    ("Peak", "Tor Lindqvist", "Glass Engine", "Bm", 130, 2026, "#e0eafc #2c3e50", "ikkbpuDDDDbbko"),
    ("Closing", "Low Tide", "Last Ferry", "Dm", 127, 2024, "#667eea #2b0f3d", "iikbppDDbbkoo"),
    ("Closing", "Mira Holt", "Empty Platform", "F", 126, 2025, "#ff9a9e #40235f", "ikbbppDDDbkoo"),
    ("Warm up", "Sable Coast", "Tin Roof Rain", "Gm", 124, 2026, "#83a4d4 #14213d", "iikbbpDDbbkoo"),
    ("Warm up", "Juno Marsh", "Soft Machinery", "Cm", 125, 2025, "#d4a5ff #2d1b4e", "ikbbppuDDbbko"),
    ("Warm up", "Fern & Wire", "Low Sun", "C", 124, 2024, "#ffb347 #5b1e31", "ikkbppDDbbkoo"),
    ("Peak", "Orla Finch", "Red Line", "Em", 129, 2026, "#ff3b3b #1c0a0a", "ikbpuDDDbpuDDko"),
    ("Peak", "Volta Kid", "Pressure Drop", "Bm", 129, 2025, "#f5f5f5 #ff3d00", "ikkbpuDDDDbbko"),
    ("Peak", "Tor Lindqvist", "Ninth Floor", "Am", 130, 2026, "#00c6ff #001b3a", "ikbbpuDDDbpuDko"),
    ("Peak", "Anna Velk", "Hold the Signal", "Dm", 128, 2025, "#c6ffdd #155263", "ikbpuDDDbpuDDko"),
    ("Peak", "Sable Coast", "Overpass", "G", 128, 2024, "#fddb92 #2c5364", "ikkbpuDDDbpuDko"),
    ("Peak", "Orla Finch", "Carbon Copy", "F#m", 130, 2026, "#e4e4e4 #111111", "ikbbppuDDDDbko"),
    ("Closing", "Juno Marsh", "First Tram Home", "Am", 126, 2026, "#fbc2eb #3b2667", "iikbppDDbbkoo"),
    ("Closing", "Kestrel", "Long Shadows", "Em", 127, 2024, "#d9a7c7 #1f1c2c", "ikbbppDDDbkoo"),
    ("Closing", "Fern & Wire", "Salt Air", "C", 126, 2023, "#89f7fe #1a3a5f", "ikbppDDDbbkoo"),
]


def envelope(n, attack, fall):
    t = np.arange(n) / RATE
    return np.minimum(t / attack, 1) * np.exp(-t / fall)


def soften(x, over):
    return np.convolve(x, np.ones(over) / over, "same")


def song(key, bpm, form, seed):
    rng = np.random.default_rng(seed)
    minor = key.endswith("m")
    root = NOTES[key.rstrip("m")]
    beat = 60 / bpm
    total = int(len(form) * 32 * beat * RATE) + RATE
    out = np.zeros(total)

    def put(sound, second, gain):
        at = int(second * RATE)
        end = min(total, at + len(sound))
        out[at:end] += sound[: end - at] * gain

    n = int(0.32 * RATE)
    t = np.arange(n) / RATE
    kick = np.sin(2 * np.pi * (47 * t + 10 * (1 - np.exp(-t * 32)))) * envelope(n, 0.001, 0.11)
    n = int(0.09 * RATE)
    noise = rng.standard_normal(n)
    hat = (noise - soften(noise, 5)) * envelope(n, 0.001, 0.022)
    n = int(0.22 * RATE)
    noise = rng.standard_normal(n)
    clap = (soften(noise, 3) - soften(noise, 40)) * envelope(n, 0.002, 0.06)
    freq = lambda semi, octave: 440 * 2 ** ((semi - 9) / 12 + octave - 4)
    chords = [[0, 3, 7], [8, 12, 15], [3, 7, 10], [10, 14, 17]] if minor else [[0, 4, 7], [9, 12, 16], [5, 9, 12], [7, 11, 14]]
    groove = [(0.5, 0), (1.5, 0), (2.5, 0), (2.75, 12), (3.5, 0)] if seed % 2 else [(0.25, 0), (0.5, 0), (0.75, 0), (1.5, 0), (2.5, 12), (3.25, 0), (3.5, 7)]
    riff = [int(v) for v in rng.integers(0, 3, 16)]
    gate = rng.random(16) < 0.68

    def tone(f, seconds, fall, partials, wide=0.0):
        n = int(seconds * RATE)
        t = np.arange(n) / RATE
        wave = sum(np.sin(2 * np.pi * f * k * (1 + wide * (k % 2)) * t) / k for k in range(1, partials + 1) if f * k < 15000)
        return wave * envelope(n, 0.004, fall)

    basses = {(c[0], up): tone(freq(root + c[0] % 12 + up, 1), beat * 0.45, 0.16, 5) for c in chords for up in (0, 7, 12)}
    stabs = {(i, j): tone(freq(root + c[j], 4), beat * 0.5, 0.11, 7, 0.004) for i, c in enumerate(chords) for j in range(3)}
    bars = int(4 * beat * RATE)
    pads = []
    for c in chords:
        t = np.arange(bars) / RATE
        pads.append(sum(np.sin(2 * np.pi * freq(root + s, 3) * d * t) for s in c for d in (1, 1.004, 2.003)) / 9)
    for p, part in enumerate(form):
        begin = p * 32 * beat
        for b in range(32):
            at, chord = begin + b * beat, (b // 8) % 4
            last = b >= 28
            if part in "ikbDo" and not (last and part in "kb"):
                put(kick, at, 0.95)
            if part in "kbDo" or (part == "i" and b >= 16):
                put(hat, at + beat / 2, 0.32)
            if part in "bD" and b % 2:
                put(clap, at, 0.45)
            if part == "D":
                for q in range(4):
                    put(hat, at + q * beat / 4, 0.13)
            if part == "u":
                hits = 1 if b < 16 else 2 if b < 24 else 4
                for q in range(hits):
                    put(clap, at + q * beat / hits, 0.12 + 0.4 * b / 32)
            if part in "pu" and b % 4 == 0:
                swell = np.linspace(b / 32, (b + 4) / 32, bars) if part == "p" else np.linspace(0.5 + b / 64, 0.5 + (b + 4) / 64, bars)
                put(pads[chord] * swell, at, 0.75)
            if part in "kbD" and b % 4 == 0:
                for step, up in groove:
                    put(basses[(chords[chord][0], up)], at + step * beat, 0.42 if part != "k" else 0.25)
            if part in "Du" or (part == "p" and b >= 16) or (part == "b" and p > 5):
                loud = {"D": 0.3, "u": 0.16, "p": 0.12, "b": 0.12}[part]
                for q in range(4):
                    if gate[(b * 4 + q) % 16]:
                        put(stabs[(chord, riff[(b * 4 + q) % 16])], at + q * beat / 4, loud)
    out = np.tanh(out * 1.15)
    return (out / np.abs(out).max() * 30000).astype("<i2")


def cover(colours, seed, path):
    rng = np.random.default_rng(seed + 100)
    a, b = (np.array([int(c[i : i + 2], 16) for i in (1, 3, 5)]) for c in colours.split())
    y, x = np.mgrid[0:600, 0:600] / 600
    turn = rng.random() * np.pi
    mixed = np.clip((x - 0.5) * np.cos(turn) + (y - 0.5) * np.sin(turn) + 0.5, 0, 1)[..., None]
    img = Image.fromarray((a * (1 - mixed) + b * mixed).astype("uint8"))
    layer = Image.new("L", img.size)
    draw = ImageDraw.Draw(layer)
    for i in range(7):
        r, (cx, cy) = 60 + i * 45, rng.integers(200, 400, 2)
        shape = [(cx - r, cy - r), (cx + r, cy + r)]
        [draw.ellipse, draw.rectangle, lambda s, **k: draw.arc(s, 20 * i, 200 + 20 * i, **{"fill": 200, "width": 14})][seed % 3](shape, outline=170 - i * 15, width=8)
    img.paste(Image.new("RGB", img.size, "white"), mask=layer.filter(ImageFilter.GaussianBlur(1)))
    img.save(path)


def make(job):
    i, (folder, artist, title, key, bpm, year, colours, form) = job
    place = Path(sys.argv[1]) / folder
    place.mkdir(parents=True, exist_ok=True)
    art = place / f".{i}.png"
    cover(colours, i, art)
    tags = {"title": title, "artist": artist, "BPM": bpm, "INITIALKEY": key, "date": year}
    args = ["ffmpeg", "-v", "error", "-y", "-f", "s16le", "-ar", str(RATE), "-ac", "1", "-i", "-", "-i", str(art), "-map", "0", "-map", "1", "-c:v", "png", "-disposition:v", "attached_pic"]
    for k, v in tags.items():
        args += ["-metadata", f"{k}={v}"]
    subprocess.run([*args, str(place / f"{artist} - {title}.flac")], input=song(key, bpm, form, i).tobytes(), check=True)
    art.unlink()
    return title


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    with ThreadPoolExecutor(5) as pool:
        print(*pool.map(make, enumerate(TRACKS)), sep="\n")
