#!/usr/bin/env python3
"""Speaks the voice test's phrases with Piper voices into WAV files.

docs/plan-amendments.md, "Testing voice to text with generated speech": every
phrase of tests/voice/phrases.txt, in every voice given, at two speeds, each
clean and with TV-like noise mixed in, written to target/voice-samples/ (not
committed: voices on a build PC stay on that PC).

Nothing is hard-coded about this PC. Two environment variables say where things are:

  TENFOOT_TTS_PYTHON  a Python that can `import piper` (piper-tts); this script
                      runs itself again with it when the current Python cannot
  TENFOOT_TTS_VOICES  Piper voices: .onnx paths separated by ';' (each with its
                      .onnx.json next to it)

Optional: TENFOOT_VOICE_SAMPLES (the output folder; default target/voice-samples).

Output: <folder>/<voice>/<speed>-<noise>/NN.wav (16-bit mono at the voice's own
rate; the recognizer resamples, as it does a microphone) and <folder>/index.tsv
(file, voice, speed, noise, phrase, action). It only reads the voice files; it
never starts, stops or changes another program.

    python scripts/make_voice_samples.py
"""

from __future__ import annotations

import os
import random
import subprocess
import sys
import wave
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PHRASES = ROOT / "tests" / "voice" / "phrases.txt"
# Piper's length scale: 1.0 is the voice's own pace, 0.8 a fast talker.
SPEEDS = {"normal": 1.0, "fast": 0.8}
# Noise under the speech: a TV programme in the room, about 10 dB below the voice.
NOISE_SNR_DB = 10.0


def read_phrases(path: Path) -> list[tuple[str, str]]:
    """(said, action) pairs; '#' lines and blank lines are skipped."""
    pairs = []
    for line in path.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        said, _, action = line.partition("|")
        pairs.append((said.strip(), action.strip()))
    return pairs


def missing(what: str, how: str) -> None:
    print(f"MISSING: {what}  How to fix: {how}")


def tv_noise(n: int, rate: int, seed: int):
    """Pink-ish noise with a slow, speech-like loudness wobble: a TV in the room
    without copying any real programme."""
    import numpy as np

    rng = np.random.default_rng(seed)
    white = rng.standard_normal(n + rate)
    # Pink-ish: a cascade of one-pole low-passes, summed.
    pink = np.zeros_like(white)
    for alpha, gain in ((0.99, 0.5), (0.95, 0.3), (0.7, 0.2)):
        state = 0.0
        out = np.empty_like(white)
        for i, x in enumerate(white):
            state = alpha * state + (1 - alpha) * x
            out[i] = state
        pink += gain * out / (np.std(out) + 1e-9)
    t = np.arange(len(pink)) / rate
    wobble = 0.6 + 0.4 * np.abs(np.sin(2 * np.pi * 3.1 * t + rng.uniform(0, 6))) * np.abs(
        np.sin(2 * np.pi * 0.7 * t)
    )
    noise = pink * wobble
    return noise[rate : rate + n]


def mix(samples, noise, snr_db: float):
    import numpy as np

    speech = samples.astype(np.float64)
    p_speech = np.mean(speech**2) + 1e-9
    p_noise = np.mean(noise**2) + 1e-9
    scale = np.sqrt(p_speech / (p_noise * 10 ** (snr_db / 10)))
    mixed = speech + noise * scale
    peak = np.max(np.abs(mixed))
    if peak > 32000:
        mixed *= 32000 / peak
    return mixed.astype(np.int16)


def write_wav(path: Path, samples, rate: int) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(rate)
        w.writeframes(samples.tobytes())


def speak(voice, text: str, length_scale: float):
    """Piper's audio for one phrase: (int16 samples, sample rate), with a
    quarter second of silence before and after, as someone pausing."""
    import numpy as np
    from piper import SynthesisConfig

    config = SynthesisConfig(length_scale=length_scale)
    chunks = list(voice.synthesize(text, syn_config=config))
    rate = chunks[0].sample_rate
    audio = np.concatenate([c.audio_int16_array for c in chunks])
    pad = np.zeros(rate // 4, dtype=np.int16)
    return np.concatenate([pad, audio, pad]), rate


def main() -> int:
    try:
        import numpy  # noqa: F401
        import piper  # noqa: F401
    except ImportError:
        python = os.environ.get("TENFOOT_TTS_PYTHON")
        if python and Path(python).exists() and Path(python).resolve() != Path(sys.executable).resolve():
            return subprocess.call([python, str(Path(__file__).resolve()), *sys.argv[1:]])
        missing(
            "a Python with Piper (piper-tts)",
            "set TENFOOT_TTS_PYTHON to a python.exe that can `import piper`",
        )
        return 1
    from piper import PiperVoice

    voices = [Path(v) for v in os.environ.get("TENFOOT_TTS_VOICES", "").split(";") if v.strip()]
    if not voices:
        missing("Piper voices", "set TENFOOT_TTS_VOICES to .onnx paths separated by ';'")
        return 1
    for v in voices:
        if not v.is_file() or not Path(f"{v}.json").is_file():
            missing(f"the voice {v.name}", "give an .onnx path with its .onnx.json next to it")
            return 1

    out = Path(os.environ.get("TENFOOT_VOICE_SAMPLES", ROOT / "target" / "voice-samples"))
    phrases = read_phrases(PHRASES)
    rows = ["file\tvoice\tspeed\tnoise\tphrase\taction"]
    names: set[str] = set()
    for onnx in voices:
        # A short, readable name for the folder (two exports of one voice stay apart).
        name = onnx.stem.replace("en_US-", "").replace("en_us-", "").replace("-medium", "").replace("-high", "")
        base = name
        n = 2
        while name in names:
            name, n = f"{base}-{n}", n + 1
        names.add(name)
        print(f"{name}: {len(phrases)} phrases x {len(SPEEDS)} speeds x clean/noisy")
        voice = PiperVoice.load(str(onnx))
        for speed, scale in SPEEDS.items():
            for i, (said, action) in enumerate(phrases, start=1):
                samples, rate = speak(voice, said, scale)
                seed = random.Random(f"{name}-{speed}-{i}").randrange(2**31)
                for noise in ("clean", "noisy"):
                    data = samples if noise == "clean" else mix(samples, tv_noise(len(samples), rate, seed), NOISE_SNR_DB)
                    rel = Path(name) / f"{speed}-{noise}" / f"{i:02}.wav"
                    write_wav(out / rel, data, rate)
                    rows.append(f"{rel.as_posix()}\t{name}\t{speed}\t{noise}\t{said}\t{action}")
    (out / "index.tsv").write_text("\n".join(rows) + "\n", encoding="utf-8")
    print(f"{len(rows) - 1} files in {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
