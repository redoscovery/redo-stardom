# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy"]
# ///
"""Synthesize the game's 8-bit style sound effects.

Usage (from repo root, needs ffmpeg):
  uv run tools/sfx.py            # writes assets/audio/se/<name>.ogg

Square / triangle / noise voices with short envelopes, like a PC-98 FM-less
beeper. Every effect is a list of notes, so they are easy to retune here.
"""

import subprocess
import tempfile
import wave
from pathlib import Path

import numpy as np

RATE = 22050
OUT = Path("assets/audio/se")


def tone(freq, dur, wave_kind="square", vol=0.35, decay=6.0, duty=0.5):
    t = np.arange(int(RATE * dur)) / RATE
    if wave_kind == "square":
        phase = (t * freq) % 1.0
        sig = np.where(phase < duty, 1.0, -1.0)
    elif wave_kind == "triangle":
        phase = (t * freq) % 1.0
        sig = 4 * np.abs(phase - 0.5) - 1
    elif wave_kind == "noise":
        # stepped noise: hold each random value for one "period"
        step = max(1, int(RATE / max(freq, 1)))
        vals = np.random.default_rng(7).uniform(-1, 1, len(t) // step + 1)
        sig = np.repeat(vals, step)[: len(t)]
    else:
        raise ValueError(wave_kind)
    env = np.exp(-decay * t)
    # 3 ms attack to avoid clicks
    attack = min(len(t), int(RATE * 0.003))
    env[:attack] *= np.linspace(0, 1, attack)
    return sig * env * vol


def silence(dur):
    return np.zeros(int(RATE * dur))


def seq(*parts):
    return np.concatenate(parts)


def note(n):
    """MIDI note number -> Hz."""
    return 440.0 * 2 ** ((n - 69) / 12)


EFFECTS = {
    # UI button press: short high blip
    "click": lambda: tone(note(84), 0.05, duty=0.25, vol=0.25, decay=40),
    # dialogue advance / menu move: softer, lower
    "blip": lambda: tone(note(79), 0.035, "triangle", vol=0.3, decay=60),
    # confirm / plan set: two rising notes
    "confirm": lambda: seq(
        tone(note(76), 0.06, duty=0.25, decay=20),
        tone(note(83), 0.10, duty=0.25, decay=14),
    ),
    # day stamp in the weekly show: thump + noise
    "stamp": lambda: tone(note(45), 0.09, "triangle", vol=0.6, decay=30)
    + np.pad(tone(3000, 0.05, "noise", vol=0.15, decay=60), (0, int(RATE * 0.04))),
    # great day: quick major arpeggio
    "great": lambda: seq(*[tone(note(n), 0.06, duty=0.25, decay=18) for n in (72, 76, 79, 84)]),
    # failed day: falling minor second
    "fail": lambda: seq(
        tone(note(60), 0.10, duty=0.5, decay=8, vol=0.3),
        tone(note(59), 0.18, duty=0.5, decay=8, vol=0.3),
    ),
    # money in: coin chime
    "cash": lambda: seq(
        tone(note(88), 0.05, duty=0.25, decay=25),
        tone(note(93), 0.22, duty=0.25, decay=10),
    ),
    # crisis: two-tone alarm, twice
    "alarm": lambda: seq(
        *[
            tone(note(n), 0.12, duty=0.5, decay=2, vol=0.3)
            for n in (81, 76, 81, 76)
        ]
    ),
    # award winner: short fanfare
    "fanfare": lambda: seq(
        tone(note(67), 0.10, duty=0.25, decay=6),
        tone(note(67), 0.10, duty=0.25, decay=6),
        tone(note(67), 0.10, duty=0.25, decay=6),
        tone(note(72), 0.45, duty=0.25, decay=3),
        silence(0.05),
        tone(note(76), 0.15, duty=0.25, decay=6),
        tone(note(79), 0.60, duty=0.25, decay=2.5),
    ),
}


def write_ogg(name, samples):
    samples = np.clip(samples, -1, 1)
    pcm = (samples * 32767).astype(np.int16)
    with tempfile.NamedTemporaryFile(suffix=".wav") as tmp:
        with wave.open(tmp.name, "wb") as w:
            w.setnchannels(1)
            w.setsampwidth(2)
            w.setframerate(RATE)
            w.writeframes(pcm.tobytes())
        out = OUT / f"{name}.ogg"
        subprocess.run(
            [
                "ffmpeg", "-loglevel", "error", "-y", "-i", tmp.name,
                # ffmpeg's built-in encoder (no libvorbis needed); it wants stereo
                "-c:a", "vorbis", "-strict", "-2", "-ac", "2", str(out),
            ],
            check=True,
        )
        print("ok  ", out)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for name, make in EFFECTS.items():
        write_ogg(name, make())


if __name__ == "__main__":
    main()
