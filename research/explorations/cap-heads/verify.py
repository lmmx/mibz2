"""Extend cost-map/lean_verify's exact reference with the primary-row split."""
import os
import subprocess
import sys
import tempfile
from itertools import groupby
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
LEAN = ROOT / "research/lean-bwt"
sys.path.insert(0, str(ROOT / "research/cost-map"))
import lean_verify as shared  # noqa: E402


def cases():
    for text in (b"banana", b"abababab", b"mississippi", b"a" * 17, b"a" * 143,
                 b"a" * 144 + b"b", b"x" * 272 + b"y" * 30, b"ab" * 130 + b"z"):
        column, p = shared.bwt_encode(text)
        ws = [len(list(group)) for _, group in groupby(column)]
        top, bot, widths, words, m, n = shared.build_open_aux_iet(column, 16)
        # This existing helper computes the unmarked auxiliary width.
        assert shared.rust_style_elim(top, bot, widths, words, m)["total_width"] == m
        assert n == sum(ws)
        s = sum(w > 16 for w in ws)
        yield f"example : localSum (List.flatMap emit {ws}) = ({m},{s}) := by decide"
        for primary in {p, 0, 1, n // 2, n - 1}:
            pos = 0
            for w in ws:
                if pos <= primary < pos + w:
                    row = int(w > 16)
                    strip = int(w > 16 and pos < primary < pos + w - 1)
                    break
                pos += w
            yield f"example : marked {ws} {primary} = ({m + row},{s + strip}) := by decide"


with tempfile.TemporaryDirectory() as tmp:
    env = dict(os.environ, LEAN_PATH=tmp)
    subprocess.run(["lean", "-o", f"{tmp}/CapHeads.olean", "CapHeads.lean"], cwd=HERE, check=True)
    tests = list(cases())
    path = Path(tmp) / "Check.lean"
    path.write_text("import CapHeads\nopen LeanBwt.CapHeads\n" + "\n".join(tests) + "\n")
    subprocess.run(["lean", path], env=env, cwd=HERE, check=True)
    print(f"{len(tests)} reference equalities passed", flush=True)
    if "--core" not in sys.argv:
        subprocess.run(["lake", "env", "lean", HERE / "TourBound.lean"], cwd=LEAN, env=env, check=True)
