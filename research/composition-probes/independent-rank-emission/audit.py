"""Verify release features and actual code layout before paying attention to timing."""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

P = Path(__file__).resolve().parent
S = Path(os.environ["S"])
sys.path.insert(0, str(P.parents[2]/"bench"))
import jcc_aligned as jc

HOT = ("spell_inline_long_avx2", "wire_fwd_edges_plain_avx2", "run_out_u16_const_bits",
       "eliminate_narrow_bm8_avx2", "try_direct_crc", "try_queue_crc",
       "spell_direct_crc", "crc::clmul_update", "spell_program_page")
HEAD = re.compile(r"^([0-9a-f]+) <(.+)>:$")


def census(folder, layout):
    binary = folder/"clock"
    [fingerprint] = (folder/"target/release/.fingerprint").glob("mibz2-*/lib-mibz2.json")
    fp = json.loads(fingerprint.read_text())
    flags = "-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp".split()
    assert fp["rustflags"] == ([] if layout == "D" else flags)
    info = jc.inspect_binary(binary)
    info.update(features=json.loads(fp["features"]), rustflags=fp["rustflags"],
                profile=fp["profile"], rustc=fp["rustc"])
    raw = (folder/"dis").read_text()
    assert raw == subprocess.check_output(["objdump", "-dC", "-Mintel", "clock"], cwd=folder, text=True)
    hot = {}
    counts = crossings = 0
    name = ""
    for line in raw.splitlines():
        if m := HEAD.match(line):
            addr, name = m.groups()
            if "mibz2::" in name and any(k in name for k in HOT):
                hot[name] = [addr, []]
            continue
        if "mibz2::" not in name:
            continue
        if (m := jc.JCC_RE.match(line)) and re.match(r"\s+[0-9a-f]+\b", line[m.end():]):
            a = int(m[1], 16)
            counts += 1
            crossings += int((a % 32) + len(m[2].split()) >= 32)
        if name in hot:
            hot[name][1].append(line)
    info["including_generics"] = dict(branches=counts, crossings=crossings)
    print("branches", counts, crossings, info["mibz2_jcc_total"], info["mibz2_unfused_32b_crossings"])
    assert counts > 0 and (crossings == 0) == (layout == "J")
    kernels = {}
    for name, (addr, lines) in hot.items():
        body = "\n".join(lines)
        kernels[name] = dict(address=addr, lines=len(lines), ymm=body.count("ymm"),
                             xmm=body.count("xmm"), pclmul=body.count("pclmul"),
                             sha256=hashlib.sha256(body.encode()).hexdigest())
    for key, field in (("spell_inline_long_avx2", "xmm"), ("eliminate_narrow_bm8_avx2", "ymm"),
                       ("run_out_u16_const_bits", "lines"), ("wire_fwd_edges_plain_avx2", "ymm"),
                       ("crc::clmul_update", "pclmul")):
        assert any(row[field] for n, row in kernels.items() if key in n), (key, field)
    info["kernels"] = kernels
    print(folder.name, info["sha256"][:12], info["text_bytes"], info["mibz2_unfused_32b_crossings"],
          crossings, len(kernels), flush=True)
    return info


def audit(arm):
    d, j = [census(S/(arm+"-"+layout), layout) for layout in "DJ"]
    assert d["sha256"] != j["sha256"] and j["text_bytes"] > d["text_bytes"]
    assert d["mibz2_unfused_32b_crossings"] > 0 and j["mibz2_unfused_32b_crossings"] == 0
    path = P/"evidence"/(arm+"-code.json")
    comp = {"D": d, "J": j, "compiler": subprocess.check_output(["rustc", "-vV"], text=True)}
    base = comp if arm == "base" else json.loads(path.with_name("base-code.json").read_text())
    assert base["compiler"] == comp["compiler"]
    for record in [d,j]:
        for key in ("features", "profile", "rustc"):
            assert record[key] == base["D"][key]
    path.write_text(json.dumps(comp, indent=2, sort_keys=True)+"\n")


if __name__ == "__main__":
    for arg in sys.argv[1:]:
        audit(arg)
