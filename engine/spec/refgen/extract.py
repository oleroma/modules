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

# Whole files that need nothing outside kotlin.math: GooPhysics, GooTrail, and BounceTaps (GooTrail's
# haptics planner, which the scenes never call). GooTrail also reads AnimQuality.rimLobes, which reads
# Android settings: refgen/src/AnimQuality.kt stands in for it with just that field.
for name in ("GooPhysics.kt", "GooTrail.kt", "BounceTaps.kt"):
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

# FeedbackEngine.kt: SwingAhead (BounceTaps uses it), from its doc comment up to FeedbackEngine's.
start = next(i for i, l in enumerate(src) if l.startswith("object SwingAhead"))
end = next(i for i, l in enumerate(src) if l.startswith("object FeedbackEngine"))
while not src[start - 1].startswith("/**"):
    start -= 1
start -= 1
while not src[end].startswith("/**"):
    end -= 1
(out / "SwingAhead.kt").write_text("\n".join(head + [""] + src[start:end]) + "\n", encoding="utf-8")
