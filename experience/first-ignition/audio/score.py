"""First Ignition • original synthesis. Render stereo PCM and isolated instrument buses."""

import numpy as np
import os
import wave
from pathlib import Path

folder = Path(os.environ["OUT"]) / "Score"
folder.mkdir(parents=True, exist_ok=True)
rate = 48000
rng = np.random.default_rng(2238)
tau = 2 * np.pi


def write(name, samples):
    with wave.open(str(folder / (name + ".wav")), "wb") as w:
        w.setnchannels(2)
        w.setframerate(rate)
        w.setsampwidth(2)
        w.writeframes(np.round(np.clip(samples, -1, 1) * 32766).astype("<i2").tobytes())


def score(short):
    duration = 1.85 if short else 12.4
    size = round(rate * duration)
    buses = {k: np.zeros((size, 2)) for k in ["Air", "Crystal", "Smith", "Crown"]}

    def play(bus, at, hz, level, attack, decay, pan=0, bend=0, wind=0):
        start = int(at * rate)
        count = min(size - start, int((attack + decay * 8) * rate))
        t = np.arange(count) / rate
        if wind:
            keys = np.arange(0, count + rate / wind, rate / wind)
            src = np.interp(t * rate, keys, rng.normal(size=len(keys)))
        else:
            phase = (
                hz * t + bend * 0.046 * (1 - np.exp(-t / 0.046)) + 0.01 * np.sin(t * 17)
            )
            src = np.sin(tau * phase)
        src *= (
            level
            * (1 - np.exp(-t / attack))
            * np.exp(-np.maximum(0, t - attack) / decay)
        )
        buses[bus][start : start + count] += src[:, None] * np.sqrt(
            [0.5 - pan * 0.48, 0.5 + pan * 0.48]
        )

    def bell(at, note, power, pan):
        for ratio, amp, dec in [
            (1, 1, 1.13),
            (2.006, 0.31, 0.55),
            (3.98, 0.095, 0.3),
            (5.13, 0.04, 0.22),
        ]:
            play("Crystal", at, note * ratio, power * amp, 0.013, dec, pan)

    if not short:
        for j, hz in enumerate([36.708, 55, 73.416, 73.68, 110, 146.832, 220, 293.665]):
            play(
                "Air",
                0.12 + j * 0.244,
                hz,
                0.091 / (1 + j * 0.12),
                1.43,
                4.5,
                (-1) ** j * 0.42,
            )
        for t, hz, pan in [
            (0.48, 587.33, -0.14),
            (1.12, 880, 0.64),
            (1.97, 1318.51, -0.72),
            (2.72, 659.25, 0.28),
            (3.22, 440, -0.62),
            (3.72, 587.33, 0.4),
            (4.22, 739.99, 0.62),
            (4.72, 880, -0.24),
        ]:
            bell(t, hz, 0.043, pan)
        for at, root in [(2.55, 55), (4.63, 49), (6.56, 55), (8.84, 36.708)]:
            for j, m in enumerate([1, 2, 3, 4.01, 6, 9.01]):
                play(
                    "Air",
                    at + 0.012 * j,
                    root * m,
                    0.116 / (1 + j * 0.65),
                    0.24,
                    1.54,
                    0.45 * np.sin(j + at),
                )
        for t in [2.22, 4.57, 7.73, 8.43]:
            for p in [-0.8, 0.8]:
                play("Air", t + 0.08 * p, 0, 0.04, 0.54, 0.37, p, wind=730)
                play("Air", t + 0.06 * p, 0, 0.012, 0.36, 0.44, p, wind=4400)
        for j, at in enumerate([5.57, 6.07, 6.57, 7.07]):
            level = 0.65 + 0.14 * j
            play("Smith", at, 47, 0.32 * level, 0.003, 0.21, bend=133)
            play("Smith", at, 0, 0.18 * level, 0.001, 0.041, wind=12900)
            play("Smith", at, 0, 0.055 * level, 0.018, 0.33, wind=3300)
            for k, m in enumerate([1, 1.493, 2.77, 4.06, 5.41, 7.01, 8.83, 11.27]):
                play(
                    "Smith",
                    at,
                    220 * m,
                    level * 0.096 / (1 + 0.56 * k),
                    0.0018,
                    0.54 / (1 + 0.32 * k),
                    (-1) ** j * 0.32,
                    bend=14,
                )
    # D–A–E–F sharp, an open fifth answered by the second and third.
    start = 0.045 if short else 8.86
    for j, hz in enumerate([293.665, 440, 659.255, 739.989]):
        bell(
            start + j * (0.148 if short else 0.264),
            hz,
            0.098,
            [-0.28, 0.48, -0.53, 0.19][j],
        )
    for j, hz in enumerate(
        [36.708, 73.416, 110, 146.83, 184.997, 220.18, 329.63, 440.38, 587.33]
    ):
        play(
            "Crown",
            start,
            hz,
            0.21 / (1 + j * 0.52),
            0.062 + j * 0.045,
            0.65 if short else 2.2,
            0.38 * np.sin(j * 3.2),
        )
    play("Crown", start, 44, 0.22, 0.006, 0.44, bend=79)
    for bus in buses.values():
        dry = bus.copy()
        for i in range(17):
            delay = int(rate * (0.053 + i * 0.041 + rng.uniform(0, 0.021)))
            bus[delay:] += dry[:-delay, :: (-1 if i % 2 else 1)] * (
                0.125 * np.exp(-i * 0.15)
            )
        fade = int(rate * (0.48 if short else 1.42))
        bus[-fade:] *= np.cos(np.linspace(0, np.pi / 2, fade))[:, None] ** 2
    total = sum(buses.values())
    gain = (0.55 if short else 0.78) / np.abs(total).max()
    if not short:
        for key, bus in buses.items():
            write(key, bus * gain)
    write("Awakening" if short else "First-Ignition", total * gain)


score(False)
score(True)
