"""Fail closed if the compared executables lose the intended x86 kernels or flags."""

import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys


def digest(data):
    """Give an unambiguous identity to the file or the mnemonic sequence."""
    return hashlib.sha256(data).hexdigest()


def disassemble(exe):
    """Keep all decoded instruction lines of the hot functions we compare."""
    names = {
        "mibz2::runs::front_avx2_u8": "records",
        "mibz2::runs::ranks::front": "queue",
        "mibz2::open::out_tail_tour::spell_inline_long_avx2": "spell",
        "mibz2::crc::clmul_update": "crc",
        "mibz2::crc::clmul_update_clean_rle1_v6_avx2": "fused",
        "<mibz2::open::out_tail_tour::Arena>::chase_pages": "chase",
        "<mibz2::open::out_tail_tour::Arena>::try_walk_settle": "settle",
    }
    cmd = ["objdump", "-d", "-C", "-M", "intel", "--no-show-raw-insn", exe]
    found = {}
    label = None
    for line in subprocess.check_output(cmd, text=True).splitlines():
        if line.endswith(">:"):
            label = names.get(line.partition("<")[2][:-2])
            if label:
                assert label not in found, line
                found[label] = (line.split()[0], [])
        elif label and "\t" in line:
            found[label][1].append(line.split("\t")[1].partition("#")[0].strip())
    return found


def check(root, variants, example="seqprobe"):
    """Require one compiler, profile, target and set of codegen flags per layout."""
    print(subprocess.check_output(["objdump", "--version"], text=True).splitlines()[0])
    for layout in ("default", "jcc"):
        flags = (
            [] if layout == "default" else ["-C", "llvm-args=-x86-branches-within-32B-boundaries"]
        )
        pin = {}
        print("layout", layout, "RUSTFLAGS", flags)
        for variant in variants:
            build = root / f"{variant}-{layout}/release"
            for unit in ("lib-mibz2", f"example-{example}"):
                (file,) = (build / ".fingerprint").glob(f"mibz2-*/{unit}.json")
                fp = json.loads(file.read_text())
                assert fp["rustflags"] == flags, (file, fp["rustflags"])
                features = set(json.loads(fp["features"]))
                extra = {"front-ranks", "program-ranks"}
                assert features & extra == (set() if variant == "base" else extra)
                key = [fp[k] for k in ("rustc", "profile", "compile_kind", "target")]
                key.append(sorted(features - extra))
                assert pin.setdefault(unit, key) == key
                if variant == "base":
                    print(unit, *key)
            exe = build / "examples" / example
            print(variant, digest(exe.read_bytes()))
            code = disassemble(exe)
            needed = {"records", "spell", "crc", "chase"}
            changed = {"queue", "fused", "settle"}
            if example == "ab":
                # The normal ab binary also links the stream worker's fused CRC.
                assert needed <= set(code) and "fused" in code
                assert ("queue" in code) == (variant != "base")
            else:
                assert set(code) == (needed if variant == "base" else needed | changed), code.keys()
            for name, (addr, lines) in sorted(code.items()):
                ops = [line.split()[0] for line in lines if line]
                loads = sum(bool(re.search(r"\bymm[0-9]", line)) for line in lines)
                muls = sum("pclmul" in op for op in ops)
                checks = ["vpmovmskb", "vpshufb", "bzhi", "tzcnt"]
                if name in ("records", "queue"):
                    assert loads and all(x in ops for x in checks), (variant, name)
                if name in ("crc", "fused"):
                    assert muls
                if name in ("spell", "fused"):
                    assert loads
                assert len(ops) > 10 and not any("zmm" in line for line in lines)
                print(
                    " ",
                    name,
                    addr,
                    len(ops),
                    digest(" ".join(ops).encode()),
                    f"ymm={loads}",
                    f"clmul={muls}",
                    *(f"{x}={ops.count(x)}" for x in checks),
                )


if __name__ == "__main__":
    if sys.argv[2:3] == ["--ab"]:
        check(Path(sys.argv[1]), ["base", *sys.argv[3:]], "ab")
    else:
        check(Path(sys.argv[1]), ["base", *(sys.argv[2:] or ["screen", "owned", "lazy"])])
