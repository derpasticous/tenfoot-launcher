"""Makes every interface sound equally loud (owner, 16 December 2026).

Loudness is the loudest 125 ms of the A-weighted sound (about how long the ear adds up a short sound), so a
click and a chime are heard as equally loud, which equal peaks would not give. Rewrites
launcher/slint/sounds/*/*.wav as 16-bit mono at their own rate; `--check` only measures. Needs numpy.
"""
import pathlib, sys, wave
import numpy as np

SOUNDS = pathlib.Path(__file__).resolve().parent.parent / "launcher/slint/sounds"
TOLERANCE = 0.5  # dB
PEAK = 0.8


def read(path):
    with wave.open(str(path)) as w:
        raw, width, rate = w.readframes(w.getnframes()), w.getsampwidth(), w.getframerate()
        assert w.getnchannels() == 1, path
    if width == 1:
        return (np.frombuffer(raw, np.uint8) - 128.0) / 128, rate
    return np.frombuffer(raw, "<i2") / 32768, rate


def loudness(sound, rate):
    window = int(rate * 0.125)
    padded = np.concatenate([np.zeros(window), sound - sound.mean(), np.zeros(window)])
    f = np.maximum(np.fft.rfftfreq(len(padded), 1 / rate), 1.0) ** 2
    weight = 1.2589 * 12194**2 * f**2 / (
        (f + 20.6**2) * np.sqrt((f + 107.7**2) * (f + 737.9**2)) * (f + 12194**2))
    heard = np.fft.irfft(np.fft.rfft(padded) * weight, len(padded)) ** 2
    total = np.concatenate([[0], np.cumsum(heard)])
    return 10 * np.log10((total[window:] - total[:-window]).max() / window)


def main():
    files = {p: read(p) for p in sorted(SOUNDS.glob("*/*.wav"))}
    level = {p: loudness(*s) for p, s in files.items()}
    if "--check" not in sys.argv:
        # As loud as the one that reaches the highest peak allows.
        target = min(level[p] + 20 * np.log10(PEAK / np.abs(s).max()) for p, (s, _) in files.items())
        target = min(target, -30.0)
        for p, (s, rate) in files.items():
            s = s - s.mean()
            s = s * 10 ** ((target - loudness(s, rate)) / 20)
            with wave.open(str(p), "wb") as w:
                w.setnchannels(1), w.setsampwidth(2), w.setframerate(rate)
                w.writeframes((s * 32767).round().astype("<i2").tobytes())
        files = {p: read(p) for p in files}
        level = {p: loudness(*s) for p, s in files.items()}
    for p, db in level.items():
        print(f"{p.parent.name + '/' + p.name:20} {db:6.1f} dB  peak {np.abs(files[p][0]).max():.2f}")
    spread = max(level.values()) - min(level.values())
    print(f"spread {spread:.2f} dB")
    return spread > TOLERANCE


if __name__ == "__main__":
    sys.exit(main())
