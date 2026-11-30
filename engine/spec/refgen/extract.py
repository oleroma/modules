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

# GooPhysics.kt: whole (it needs nothing outside kotlin.math).
(out / "GooPhysics.kt").write_text((menu / "GooPhysics.kt").read_text(encoding="utf-8"), encoding="utf-8")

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

try:
    commit = subprocess.check_output(["git", "-C", str(root), "rev-parse", "HEAD"], text=True).strip()
except Exception:
    commit = "unknown"
(out / "SOURCE").write_text(commit + "\n")
print("swipely", commit)
