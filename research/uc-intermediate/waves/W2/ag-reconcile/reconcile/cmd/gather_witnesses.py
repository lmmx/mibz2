"""Reconciler: copy the readers' scaled adversarial witnesses (L, T, manifest row) into one fresh synthetic dir with
new ids, so they can be re-run through W2's composed body (fk2 checked/unchecked constructor -> ck checked consumer)
without touching the readers' dirs. usage: python3 -I gather_witnesses.py SCRATCH OUTDIR"""
import os, shutil, sys
S, OUT = sys.argv[1], sys.argv[2]
# (source synth dir relative to scratch, source id, new id, provenance)
CASES = [
    ("agr-asmb/synthw/synth", 41, 141, "ag-spi-math-basis case 41: count byte ',' inside words (primal_rle1_count_eq_sep_exact)"),
    ("agr-asmb/synthw/synth", 44, 144, "ag-spi-math-basis case 44: hidden comma-free psi cycle (hidden_cycle_counterexample)"),
    ("agr-asmb/synthw/synth", 45, 145, "ag-spi-math-basis case 45: two psi cycles both holding ',' (exMulti6)"),
    ("lb-synth/synth", 40, 240, "lean-bounds case 40: CE2 scaled, eBWT{A with commas, B without}"),
    ("lb-synth/synth", 41, 241, "lean-bounds case 41: non-periodic two-cycle eBWT{A,C}, X on both cycles"),
    ("lb-synth/synth", 56, 256, "lean-bounds case 56: non-periodic two-cycle eBWT, X on both cycles"),
    ("agr-smb/synth/synth", 103, 303, "spi-math-basis case 103: X-free second psi cycle"),
    ("agr-smb/synth/synth", 104, 304, "spi-math-basis case 104: two cycles, both with ','"),
    ("agr-smb/synth/synth", 105, 305, "spi-math-basis case 105: p's cycle comma-free, every ',' on the second cycle"),
    ("agrec-sf-synth/synth", 101, 401, "spi-foundations case 101: wrap word inside another word's X-rank interval"),
    ("agrec-sf-synth/synth", 102, 402, "spi-foundations case 102: wrap word 'ab' inside 'abc,' interval"),
]
os.makedirs(f"{OUT}/synth", exist_ok=True)
rows = ["ord\tidx\tn\tprimary\tcrc\truns\trecords"]
for src, i, j, why in CASES:
    d = f"{S}/{src}"
    if not os.path.exists(f"{d}/b{i:04d}.L"):
        alt = os.path.dirname(d)
        d = alt if os.path.exists(f"{alt}/b{i:04d}.L") else d
    man = {int(l.split("\t")[0]): l.rstrip("\n").split("\t") for l in open(f"{d}/manifest.tsv") if l[0].isdigit()}
    r = man[i]
    shutil.copyfile(f"{d}/b{i:04d}.L", f"{OUT}/synth/b{j:04d}.L")
    shutil.copyfile(f"{d}/b{i:04d}.T", f"{OUT}/synth/b{j:04d}.T")
    r[0] = r[1] = str(j)
    rows.append("\t".join(r))
    print(j, "<-", f"{d}/b{i:04d}", "|", why)
open(f"{OUT}/synth/manifest.tsv", "w").write("\n".join(rows) + "\n")
