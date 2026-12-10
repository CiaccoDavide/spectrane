#!/usr/bin/env python3
"""Synthesize short stereo showcase WAVs for Spectrane documentation demos."""

from __future__ import annotations

import math
import struct
import wave
from pathlib import Path

SR = 48_000
ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "docs" / "media" / "audio"


def clamp(x: float, lo: float = -1.0, hi: float = 1.0) -> float:
    return lo if x < lo else hi if x > hi else x


def env_adsr(t: float, a: float, d: float, s: float, r: float, dur: float) -> float:
    if t < 0 or t > dur:
        return 0.0
    if t < a:
        return t / max(a, 1e-6)
    if t < a + d:
        return 1.0 - (1.0 - s) * ((t - a) / max(d, 1e-6))
    if t < dur - r:
        return s
    return s * max(0.0, (dur - t) / max(r, 1e-6))


def write_wav(path: Path, left: list[float], right: list[float] | None = None) -> None:
    right = right or left
    n = min(len(left), len(right))
    peak = max(1e-9, max(abs(left[i]) for i in range(n)), max(abs(right[i]) for i in range(n)))
    scale = 0.92 / peak
    path.parent.mkdir(parents=True, exist_ok=True)
    with wave.open(str(path), "w") as w:
        w.setnchannels(2)
        w.setsampwidth(2)
        w.setframerate(SR)
        frames = bytearray()
        for i in range(n):
            l = int(clamp(left[i] * scale) * 32767)
            r = int(clamp(right[i] * scale) * 32767)
            frames += struct.pack("<hh", l, r)
        w.writeframes(frames)
    print(f"wrote {path} ({n / SR:.1f}s)")


def kick_pulse(dur: float = 10.0) -> tuple[list[float], list[float]]:
    n = int(SR * dur)
    L = [0.0] * n
    R = [0.0] * n
    bpm = 128.0
    beat = 60.0 / bpm
    for i in range(n):
        t = i / SR
        # Kick every beat
        bt = t % beat
        kick = math.sin(2 * math.pi * (55.0 * math.exp(-bt * 18.0)) * bt) * math.exp(-bt * 9.0) * 1.2
        # Hat on eighths
        et = (t % (beat * 0.5))
        hat = ((i * 1103515245 + 12345) & 0x7FFF) / 32768.0 - 0.5
        hat *= math.exp(-et * 55.0) * 0.22
        # Soft sub
        sub = 0.12 * math.sin(2 * math.pi * 45.0 * t)
        s = kick + hat + sub
        L[i] = s
        R[i] = s * 0.92 + hat * 0.3
    return L, R


def bass_drone(dur: float = 12.0) -> tuple[list[float], list[float]]:
    n = int(SR * dur)
    L = [0.0] * n
    R = [0.0] * n
    for i in range(n):
        t = i / SR
        am = 0.55 + 0.45 * math.sin(2 * math.pi * 0.12 * t)
        fund = math.sin(2 * math.pi * 55.0 * t)
        harm = 0.35 * math.sin(2 * math.pi * 110.0 * t + 0.2)
        s = (fund + harm) * am * 0.7
        L[i] = s
        R[i] = s * 0.95
    return L, R


def melody_arp(dur: float = 12.0) -> tuple[list[float], list[float]]:
    # A minor: A3 C4 E4 A4
    notes = [220.0, 261.63, 329.63, 440.0]
    step = 0.25
    n = int(SR * dur)
    L = [0.0] * n
    R = [0.0] * n
    for i in range(n):
        t = i / SR
        idx = int(t / step) % len(notes)
        local = t % step
        hz = notes[idx]
        e = env_adsr(local, 0.01, 0.05, 0.55, 0.12, step)
        s = math.sin(2 * math.pi * hz * t) * e * 0.45
        s += 0.2 * math.sin(2 * math.pi * hz * 2.0 * t) * e
        L[i] = s
        R[i] = s * (0.85 + 0.15 * math.sin(2 * math.pi * 0.4 * t))
    return L, R


def noise_glitch(dur: float = 10.0) -> tuple[list[float], list[float]]:
    n = int(SR * dur)
    L = [0.0] * n
    R = [0.0] * n
    state = 1
    for i in range(n):
        t = i / SR
        state = (1103515245 * state + 12345) & 0x7FFFFFFF
        noise = (state / 0x7FFFFFFF) * 2.0 - 1.0
        # Burst windows
        burst = 1.0 if (math.sin(2 * math.pi * 1.7 * t) > 0.55 or (int(t * 8) % 7 == 0 and (t * 40) % 1 < 0.15)) else 0.08
        # Crude one-pole HPF feel via differencing
        prev = noise if i == 0 else ((state ^ (state >> 3)) / 0x7FFFFFFF) * 2.0 - 1.0
        filtered = noise - 0.85 * prev
        s = filtered * burst * 0.55
        # Occasional tone tear
        if int(t * 3) % 5 == 0:
            s += 0.25 * math.sin(2 * math.pi * (400 + 900 * ((t * 17) % 1)) * t) * burst
        L[i] = s
        R[i] = -s * 0.7 + noise * burst * 0.15
    return L, R


def pad_swell(dur: float = 14.0) -> tuple[list[float], list[float]]:
    # Soft A minor triad + fifth
    freqs = [110.0, 164.81, 220.0, 329.63]
    n = int(SR * dur)
    L = [0.0] * n
    R = [0.0] * n
    for i in range(n):
        t = i / SR
        gate = env_adsr(t, 2.5, 1.0, 0.85, 3.0, dur)
        s = 0.0
        for k, hz in enumerate(freqs):
            s += math.sin(2 * math.pi * hz * t + k * 0.3) * (0.22 / (1 + k * 0.15))
        trem = 0.85 + 0.15 * math.sin(2 * math.pi * 0.2 * t)
        s *= gate * trem
        L[i] = s
        R[i] = s * 0.9 + 0.08 * math.sin(2 * math.pi * freqs[1] * t)
    return L, R


def full_mix(dur: float = 14.0) -> tuple[list[float], list[float]]:
    kL, kR = kick_pulse(dur)
    bL, bR = bass_drone(dur)
    mL, mR = melody_arp(dur)
    pL, pR = pad_swell(dur)
    n = int(SR * dur)
    L = [0.0] * n
    R = [0.0] * n
    for i in range(n):
        L[i] = kL[i] * 0.55 + bL[i] * 0.35 + mL[i] * 0.4 + pL[i] * 0.45
        R[i] = kR[i] * 0.55 + bR[i] * 0.35 + mR[i] * 0.4 + pR[i] * 0.45
        # Late glitch sprinkle
        if i / SR > dur * 0.65:
            g = ((i * 7919) & 255) / 255.0 - 0.5
            L[i] += g * 0.08
            R[i] -= g * 0.06
    return L, R


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    write_wav(OUT / "kick-pulse.wav", *kick_pulse())
    write_wav(OUT / "bass-drone.wav", *bass_drone())
    write_wav(OUT / "melody-arp.wav", *melody_arp())
    write_wav(OUT / "noise-glitch.wav", *noise_glitch())
    write_wav(OUT / "pad-swell.wav", *pad_swell())
    write_wav(OUT / "full-mix.wav", *full_mix())
    print("done")


if __name__ == "__main__":
    main()
