"""Regenerate each instrumented export and compare to the sources actually built."""

import re
import shutil
import sys
import tempfile
from hashlib import sha256
from pathlib import Path

import export
from collect import binary, sha
from evidence import D, P, read
from identity import HOT, inventory


def tree(root):
    return {
        p.relative_to(root): p.read_bytes()
        for p in root.rglob("*")
        if p.is_file() and p.relative_to(root).parts[0] != "target"
    }


def audit(work):
    reference = {}
    for variant in ("stock", "diagnostic", "census", "dose"):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp)
            export.export(path)
            vanilla = tree(path)
            shutil.copyfile(P / "probe.rs", path / "examples/c4probe.rs")
            if variant == "census":
                export.census(path)
            if variant in ("diagnostic", "dose"):
                export.diagnostic(path, variant == "dose")
            after = tree(path)
            built = tree(work / variant)
            assert after == built, (variant, set(after) ^ set(built))
            changed = sorted(k for k in after if vanilla.get(k) != after[k])
            changed_src = [p for p in changed if p.parts[0] == "src"]
            if variant == "stock":
                assert not changed_src

            # Compare every unsafe line, including pre-existing declarative wrappers.
            def unsafe_lines(blob):
                return [s for s in blob.splitlines() if re.search(rb"\bunsafe\b", s)]

            for name in changed:
                assert unsafe_lines(vanilla.get(name, b"")) == unsafe_lines(after[name])
            h = sha256()
            for name in sorted(after):
                h.update(str(name).encode() + b"\0" + sha256(after[name]).digest())
            print(
                variant,
                "tree",
                h.hexdigest(),
                "files",
                len(after),
                "changed",
                ",".join(map(str, changed)),
                "unsafe lines unchanged",
            )
        for layout in "DJ":
            exe = binary(work, variant, layout)
            pin = sha(exe)
            assert pin in (work / (variant + "-" + layout + ".log")).read_text()
            print(variant, layout, pin)
            if variant == "census":
                assert pin in (D / "census.txt").read_text()
                continue
            family = {
                name: (n > 0, ymm > 0, clmul > 0, body)
                for name, n, ymm, clmul, pad, body in inventory(exe)
            }
            assert len(family) == len(HOT) and all(x[0] for x in family.values())
            if variant in ("diagnostic", "stock"):
                recorded = [
                    r
                    for r in read(D / "code.tsv")
                    if r["build"] == variant and r["layout"] == layout
                ]
                assert len(recorded) == len(HOT)
                assert all(
                    pin == r["sha256"] and family[r["family"]][3] == r["normalized_sha256"]
                    for r in recorded
                )
            flags = {k: v[:3] for k, v in family.items()}
            assert reference.setdefault(layout, flags) == flags
    print("Exact sources under", export.TAG, "with the same required vector and CRC families")


if __name__ == "__main__":
    audit(Path(sys.argv[1]))
