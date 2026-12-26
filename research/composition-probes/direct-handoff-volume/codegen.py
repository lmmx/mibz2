#!/usr/bin/env python3
"""Check both writer implementations and how they are reached, from disassembly."""
import argparse
from collections import Counter
import hashlib
from pathlib import Path
import re
import subprocess

SYMBOLS = {
    "wire": "open::wire_fwd_edges::<1008, 1024>",
    "aa": "open::wire_fwd_edges_aa::<1008, 1024>",
    "avx": "open::wire_fwd_edges_plain_avx2::<1008, 1024>",
    "portable": "open::wire_fwd_edges_plain::<1008, 1024>",
    "bits": "runs::ranks::bitmaps",
    "front": "runs::ranks::front",
    "plan": ">::try_program_ranks",
    "profile": ">::handoff_wire",
    "sparse": "open::sparse::recover",
    "chase": ">::run_out_u16_const_bits::<17, 12>",
    "spell": "out_tail_tour::spell_inline_long_avx2",
}
HEADER = re.compile(r"^([0-9a-f]+) <(.+)>:$")
INSN = re.compile(r"^\s*([0-9a-f]+):\s+(\S+)(.*)$")


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def inspect(path, sparse, profile, excerpt=None):
    obj = subprocess.check_output(
        ["objdump", "-dC", "--no-show-raw-insn", str(path)], text=True
    )
    found, calls, reports = {}, {}, {}
    key = None
    for line in obj.splitlines():
        if m := HEADER.match(line):
            name = m[2]
            key = next((k for k, sym in SYMBOLS.items() if name.endswith(sym)), None)
            if key:
                if key in found:
                    raise ValueError(f"duplicate hot loop {key}: {name}")
                found[key] = (m[1], [line], [])
                calls[key] = set()
            continue
        if key and (insn := INSN.match(line)):
            found[key][1].append(line)
            op = insn[2]
            if op.startswith("call") or op.startswith("jmp"):
                for k, symbol in SYMBOLS.items():
                    if insn[3].endswith(symbol + ">"):
                        calls[key].add(k)
            if "nop" not in line and op not in ("int3", "data16"):
                found[key][2].append(op)
    print("file", path.name, digest(path), "disassembly", hashlib.sha256(obj.encode()).hexdigest())
    for k, (at, _, ops) in sorted(found.items()):
        cnt = Counter(ops)
        sig = hashlib.sha256(" ".join(ops).encode()).hexdigest()[:20]
        reports[k] = (cnt, sig)
        print(k, at, len(ops), sig, "vpmaskmovd", cnt["vpmaskmovd"], "vpmovzxwd",
              cnt["vpmovzxwd"], "vpmovmskb", cnt["vpmovmskb"], "calls",
              ",".join(sorted(calls[k])) or "-")
    if excerpt:
        with excerpt.open("x") as f:
            for k in ("wire", "avx", "aa", "profile", "plan", "sparse", "bits", "front"):
                if k in found:
                    print(*found[k][1], sep="\n", file=f)
    required = {"aa", "avx", "wire", "bits", "front", "chase", "spell"}
    if not required <= found.keys():
        raise ValueError(f"missing {required - found.keys()}")
    if (("sparse" in found) != sparse) or (("profile" in found) != profile):
        raise ValueError("unintended variant")
    if not {"aa", "avx"} <= calls["wire"]:
        raise ValueError("incomplete verified writer dispatch")
    if reports["avx"][0]["vpmaskmovd"] < 2 or reports["avx"][0]["vpmovzxwd"] < 2:
        raise ValueError("missing vector wire instructions")
    if reports["aa"][0]["vpmaskmovd"] or not reports["bits"][0]["vpmovmskb"]:
        raise ValueError("unexpected baseline or ranks ISA")
    caller = "profile" if profile else "plan"
    if "wire" not in calls.get(caller, ()) or (sparse and "sparse" not in calls[caller]):
        raise ValueError(f"inspect {caller} call in disassembly")
    return reports


def pair(control, trial, profile, directory=None):
    results = []
    for path, where in ((control, "base"), (trial, "s")):
        print(where, "profile" if profile else "bare")
        fn = directory / f"{where}.dis" if directory else None
        results.append(inspect(path, where == "s", profile, fn))
    for key in sorted(set(results[0]) & set(results[1])):
        print("same-opcodes" if results[0][key][1] == results[1][key][1] else "inspect-delta", key)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("base", type=Path)
    p.add_argument("trial", type=Path)
    p.add_argument("--profile", action="store_true")
    p.add_argument("--excerpt", type=Path)
    args = p.parse_args()
    pair(args.base, args.trial, args.profile, args.excerpt)
