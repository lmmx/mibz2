"""Check compiled screen arms and retain machine-code receipts before scoring."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import re
import sys

import screen

sys.path.insert(0, str(screen.HERE.parent / "factorial-stack-composition"))
import asm_check  # noqa: E402


def audit(home: Path, layout: str, arm: str) -> dict:
    exe = home / "block_screen"
    recipe = json.loads((home / "build.json").read_text())
    assert recipe["exe"] == screen.sha(exe)
    assert recipe["rustflags"] == screen.BUILDS[layout]
    assert recipe["probe"] == screen.sha(screen.HERE / "probe.rs")
    flags = "RBS" if arm in screen.OTHER or arm == "census" else "" if arm == "base" else arm
    features = screen.COMMON + [screen.FLAGS[f] for f in flags] + (["trace"] if arm == "census" else [])
    assert recipe["features"] == features
    dis = asm_check.disasm(exe)
    # The normal StreamDecoder fallback is also linked into every other inverse.
    # It keeps the compiled Open symbols even where the alternative skips Open.
    check = asm_check.check_binary(exe, layout, set("M" + flags), True)
    assert check["ok"], (layout, arm, check["errors"])
    assert asm_check.extract_fn(dis, "spell_literal_prefix_avx2")[0] == ("L" in flags)
    methods = ["find_blocks_avx2_stride2", "front_avx2_u8", "fill_avx2_trusted",
               "room_segments::<32, 1, true>", "mibz2::crc::clmul_update",
               "probe::first", "probe::second"]
    if arm in screen.OPEN or arm == "census":
        methods += ["PageSettlement<true>", "spell_inline_long_avx2"]
        if "V" in flags:
            methods.append("out_scratch_flat::FlatSliceElim")
    else:
        # Prefer the monomorphized probe over symbols also needed in fallback.
        ty = screen.OTHER[arm]
        if "Other" in ty:
            methods.append(ty)
        elif arm == "seg":
            methods.append("record::<mibz2::bwt::Segmented>")
        elif arm == "cells":
            methods.append("record::<mibz2::cells::CellsKernel")
        else:
            methods.append("record::<mibz2::cells::CellsVariant")
    bodies = {}
    for name in methods:
        found, body = asm_check.extract_fn(dis, name)
        assert found, (layout, arm, name)
        assert re.search(r"\b(zmm[0-9]+|k[0-7])\b", body) is None
        bodies[name] = hashlib.sha256(body.encode()).hexdigest()[:16]
    return {"exe": recipe["exe"], "flags": check["flags"], "details": check["details"],
            "function_disassembly_sha256_16": bodies}


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("work", type=Path)
    ap.add_argument("report", type=Path)
    ap.add_argument("--partial", action="store_true", help="assembly development only")
    args = ap.parse_args()
    report = {}
    for layout in screen.BUILDS:
        for arm in ["census", *screen.ARMS]:
            home = args.work / layout / arm
            if args.partial and not (home / "build.json").is_file():
                continue
            report[f"{layout}/{arm}"] = audit(home, layout, arm)
    print(len(report), "verified executables")
    args.report.write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
