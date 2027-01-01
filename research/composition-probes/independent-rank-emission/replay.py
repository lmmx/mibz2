"""Offline score, identity and parity checks. No credentials, binaries or corpus needed."""
import csv
from collections import defaultdict
from hashlib import sha256
import json
from pathlib import Path
from random import Random
import subprocess
import sys

P = Path(__file__).resolve().parent
E = P/"evidence"
if not __debug__:
    raise SystemExit("Run without -O. Assertions are checks.")
if (P/"SHA256SUMS").exists():
    for line in (P/"SHA256SUMS").read_text().splitlines():
        value, name = line.split("  ",1)
        assert sha256((P/name).read_bytes()).hexdigest()==value,name
    print("Pinned evidence hashes agree.")

def read(name):
    return json.loads((E/name).read_text())

def table(name):
    with (E/name).open() as f:
        return list(csv.DictReader(f,delimiter="\t"))

# Recreate the balanced seed schedule separately from the scorer.
cfg = read("E1.json")
expected = []
for spec in cfg["cells"]:
    cell, mode, w, n = spec.split(":")
    for i in range(int(n)):
        for j in ("DJ" if i%2==0 else "JD"):
            arms = ["base","E1"]
            Random(f'{cfg["seed"]}/{j}/{spec}/{i//2}').shuffle(arms)
            if i%2:
                arms.reverse()
            for pos,a in enumerate(arms):
                expected.append((j,cell,mode,w,str(i),str(pos),a))
actual = table("E1.tsv")
assert len(expected)==len(actual)==124
for key,row in zip(expected,actual,strict=True):
    assert key==tuple(row[k] for k in "layout cell mode w round order arm".split())
    assert row["fallback"]=="0"
print("E1 complete original paired order and 124 full comparisons.")

# Only the exact stored rows are accepted, including error kind, offset and prefix.
checks = defaultdict(dict)
for row in table("E1-errors.tsv"):
    key = (row["case"],row["mode"])
    arm = (row["layout"],row["arm"])
    assert arm not in checks[key]
    checks[key][arm]=tuple(row[k] for k in "sha256 result bytes digest".split())
assert len(checks)==108 and len({k[0] for k in checks})==18
for key, values in checks.items():
    assert set(values)=={(j,a) for j in "DJ" for a in ("base","E1")}
    assert len(set(values.values()))==1,key
print("108 case/API results agree across four arm-layout combinations.")

checks = (E/"E1-tests.log").read_text()
assert "wikidata x4: 838800784 output bytes, 932 programs accepted" in checks
assert [int(line.split()[3]) for line in checks.splitlines()
        if line.startswith("test result: ok. ")] == [199,1,14,7,1]
assert "FAILED" not in checks and "test result: FAILED" not in checks
print("222 targeted test successes including the 932-program bypass comparison.")
base = read("base-code.json")
for a in ("base","E1","E2","E3","E4","E5","E12"):
    ab = read(a+"-code.json")
    assert ab["D"]["sha256"]!=ab["J"]["sha256"]
    for j in "DJ":
        x = ab[j]
        assert (x["mibz2_unfused_32b_crossings"]==0)==(j=="J")
        if a in ("base","E1"):
            assert x["sha256"]==cfg["bins"][a+"-"+j]
            assert ab["compiler"]==base["compiler"]
            assert all(x[k]==base[j][k] for k in ("rustflags","features","profile","rustc"))
            assert (x["including_generics"]["crossings"]==0)==(j=="J")
            assert any("try_queue_crc" in sym for sym in x["kernels"])==(a=="E1")
        else:
            funcs=x["lines_xmm_ymm_pclmul_direct_br_cross"]
            if j=="J":
                assert all(r[-1]==0 for r in funcs.values())
            assert funcs["crc::clmul_update"][3]>0
            assert funcs["spell_inline_long_avx2"][1]>0
            assert funcs["word_and_literals" if a=="E5" else "run_out_u16_const_bits"][0]>0
print("Seven D/J binary inventories, compiler controls and executed kernel families checked.")

# The two E4 wiki files are historical, unscored and not a complete experiment.
flush = (E/"E4-flush.txt").read_text()
assert flush.count("complete 32 stores are scalar")==4 and flush.endswith("full quantum vector gate False\n")
assert not (E/"E4-score.txt").exists()
for j in "DJ":
    with (E/f"E4-{j}-wiki.txt").open() as f:
        rows=list(csv.DictReader(f,delimiter=" "))
    assert len(rows)==13 and all(r["layout"]==j and r["cell"]=="wiki" for r in rows)
    assert not (E/f"E4-{j}-h06.txt").exists()
print("E4 rejected on all four full-flush paths, no timing verdict.")
for command, name in [
    ("score E1","E1-score"), ("count","E1-counts"),
    ("bulk","E2-score"), ("paid_score","E2-paid-score"),
    ("narrow_score E3","E3-score"), ("groups","E5-geometry"),
    ("spell_score","E5-score"), ("tape_score","E6-score"),
    ("slab_score","E6-slab-score"), ("content_score","E7-score"),
    ("pivot_score","E8-score"), ("hull_score","E9-score"),
    ("resolve_score","E10-score"), ("incoming_score","E11-score"),
    ("recognize_score","E12-score"),
]:
    script,*args=command.split()
    output=subprocess.check_output([sys.executable,"-B",P/(script+".py"),*args])
    assert output==(E/(name+".txt")).read_bytes(), name
    print(name,"agrees")
print("All recorded scores reproduced.")
