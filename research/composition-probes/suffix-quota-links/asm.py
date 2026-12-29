"""Check the paid loops in each compiler output and archive compact excerpts."""

import hashlib
from pathlib import Path
import re
import sys


def report(path, tag):
    """Check the reference expansion, ranked gather, unsigned comparison and selection, and complete callers."""
    keep = [
        "wire_fwd_edges_aa::",
        "radix::paid::wire::",
        "fence::wire::",
        "Program>::chase::<131072, 12>",
        "Program>::emit>",
        "Arena>::run_out_u16_const_bits::<17, 12>",
    ]
    found = {k: [] for k in keep}
    current = None
    for line in path.read_text().splitlines():
        if re.match("^[a-f0-9]+ <", line):
            current = None
            for k in keep:
                if k in line:
                    current = [line]
                    found[k].append(current)
                    break
        elif current is not None and line.strip():
            current.append(line.strip())
    mode = "whole" if found[keep[2]] else "constructor"
    assert len(found[keep[0]]) == (2 if mode == "whole" else 1)
    assert len(found[keep[1 if mode == "constructor" else 2]]) == 1
    if mode == "whole":
        assert [len(found[k]) for k in keep[3:]] == [1, 2, 2]
    print(tag, mode, "skylake", hashlib.sha256(path.with_suffix("").read_bytes()).hexdigest())
    for i, k in enumerate(keep):
        for unit in found[k]:
            s = "\n".join(unit)
            assert "%zmm" not in s
            print(
                unit[0],
                "ymm",
                s.count("%ymm"),
                "gather",
                s.count("vpgatherdd"),
                "max",
                s.count("vpmaxud"),
                "add",
                s.count("vpaddd"),
            )
            if i == 0:
                assert re.search(r"vpmovzxwd .*%ymm", s) and "%ymm" in s
                print(next(r for r in unit if "vpmovzxwd" in r and "%ymm" in r))
            if i in (1, 2):
                g = next(j for j, r in enumerate(unit) if "vpgatherdd" in r)
                kernel = unit[g : g + 18]
                assert any("vpmaxud" in r for r in kernel)
                assert any("vblendvps" in r for r in kernel)
                assert any("vpaddd" in r for r in kernel)
                print("\n".join(kernel))


if __name__ == "__main__":
    for arg in sys.argv[1:]:
        label, name = arg.split("=")
        report(Path(name), label)
