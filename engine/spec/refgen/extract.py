"""Copies the parts of swipely the reference generator runs, unchanged, from a swipely checkout.

    python3 extract.py <swipely checkout> <out dir>

Only whole files or whole top-level classes are copied, so the reference is swipely's own code.
"""
import pathlib
import subprocess
import sys

root = pathlib.Path(sys.argv[1])
out = pathlib.Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
menu = root / "app/src/main/java/app/swipely/menu"

# Whole files that need nothing outside kotlin.math: GooPhysics, GooTrail, BounceTaps (GooTrail's
# haptics planner, which the scenes never call), and the frame's parts: AnimQuality (it reads
# Android settings: refgen/src/Prefs.kt stands in for them), EngineSleep, and InnerFx with GlowMotion
# (GlowMotion reads the surface liquid's stepper: refgen/src/SurfaceStir.kt stands in for it).
for name in ("GooPhysics.kt", "GooTrail.kt", "BounceTaps.kt", "AnimQuality.kt", "EngineSleep.kt", "InnerFx.kt"):
    (out / name).write_text((menu / name).read_text(encoding="utf-8"), encoding="utf-8")

# FeedbackEngine.kt: its package and imports, then OscStep and GooBody, up to BodyDrive's doc comment.
src = (menu / "FeedbackEngine.kt").read_text(encoding="utf-8").splitlines()
start = next(i for i, l in enumerate(src) if l.startswith("class OscStep"))
end = next(i for i, l in enumerate(src) if l.startswith("class BodyDrive"))
while not src[start - 1].startswith("/**"):
    start -= 1
start -= 1
while not src[end].startswith("/**"):
    end -= 1
head = [l for l in src[:start] if l.startswith(("package", "import"))]
(out / "GelBody.kt").write_text("\n".join(head + [""] + src[start:end]) + "\n", encoding="utf-8")

# FeedbackEngine.kt: BodyDrive (GooTrail holds one), from its doc comment up to FingerState's.
start = end
end = next(i for i, l in enumerate(src) if l.startswith("class FingerState"))
while not src[end].startswith("/**"):
    end -= 1
(out / "BodyDrive.kt").write_text("\n".join(head + [""] + src[start:end]) + "\n", encoding="utf-8")

try:
    commit = subprocess.check_output(["git", "-C", str(root), "rev-parse", "HEAD"], text=True).strip()
except Exception:
    commit = "unknown"
(out / "SOURCE").write_text(commit + "\n")
print("swipely", commit)

# FeedbackEngine.kt: everything from FingerState's doc comment to the end (FingerState, FeedbackSignals,
# FeedbackEvent(s), SwingAhead, which BounceTaps uses, and the FeedbackEngine object).
start = next(i for i, l in enumerate(src) if l.startswith("class FingerState"))
while not src[start - 1].startswith("/**"):
    start -= 1
start -= 1
(out / "Feedback.kt").write_text("\n".join(head + [""] + src[start:]) + "\n", encoding="utf-8")

# FluidSim.kt: FluidLook, FluidInput, FluidOutput and FluidCore (the liquid itself), up to FluidSim's
# doc comment; SurfaceMotion.kt: SurfaceMotion and Slosh (FluidInput holds one), up to SurfaceStir's.
# FluidCore reads DiscShape's ids: refgen/src/DiscShape.kt stands in for it (FanShapes.kt draws paths).
def upto(name, stop):
    src = (menu / name).read_text(encoding="utf-8").splitlines()
    end = next(i for i, l in enumerate(src) if l.startswith(stop))
    while not src[end].startswith("/**"):
        end -= 1
    return "\n".join(src[:end]) + "\n"
(out / "FluidCore.kt").write_text(upto("FluidSim.kt", "object FluidSim"), encoding="utf-8")
(out / "Slosh.kt").write_text(upto("SurfaceMotion.kt", "object SurfaceStir"), encoding="utf-8")

# The sound: the voices, the reverb, the low cut and the wobble (Synth.kt), the mixer (SynthMixer.kt)
# and the goo's sounds and effects (SoundBank.kt). SoundBank.kt reads and writes JSON and names the
# Haptic enum: refgen/src/Json.kt and refgen/src/Haptic.kt stand in for them (the scenes use neither).
gesture = root / "app/src/main/java/app/swipely/gesture"
for name in ("Synth.kt", "SynthMixer.kt", "SoundBank.kt"):
    (out / name).write_text((gesture / name).read_text(encoding="utf-8"), encoding="utf-8")

# The Lamp (data/Lamp.kt): the one light outside the goo, its way and the shadow's.
data = root / "app/src/main/java/app/swipely/data"
(out / "Lamp.kt").write_text((data / "Lamp.kt").read_text(encoding="utf-8"), encoding="utf-8")

# The click maker: ClickTuning, Pitch and RatchetSynth (RatchetSynth.kt), the tunes (Melodies.kt),
# and ClickSound.kt up to the ClickSound class (SoundSetup, SoundFx, ClickAt, SoundLook), less its
# Android import (only ClickSound itself reads a Context).
for name in ("RatchetSynth.kt", "Melodies.kt"):
    (out / name).write_text((gesture / name).read_text(encoding="utf-8"), encoding="utf-8")
src = (gesture / "ClickSound.kt").read_text(encoding="utf-8").splitlines()
end = next(i for i, l in enumerate(src) if l.startswith("class ClickSound"))
while not src[end].startswith("/**"):
    end -= 1
keep = [l for l in src[:end] if not l.startswith("import android.")]
(out / "ClickSetup.kt").write_text("\n".join(keep) + "\n", encoding="utf-8")
