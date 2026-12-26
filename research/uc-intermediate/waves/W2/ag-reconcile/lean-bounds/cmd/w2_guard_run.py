"""RECONCILE COPY (lean-bounds): W2 spi--check malformed_run.py, unchanged except: the synth ids are those of
w2_guard_synth.py and the export dir is under SYNTHDIR. Original docstring follows.
spi--check malformed/edge driver: for each synthetic case, the CHECKED constructor (fk xport) then the CHECKED
consumer (ck spi-b), one process each, 60 s timeout. Outcome classes:
  exact        consumer output == unrle(reference T) and CRC equal
  refuse:*     a controlled refusal (admission, MAXD/CAP/FCAP, G1*, pieces/psi-cover, V/D gate, chase) -> fall back to Open
  MISMATCH     wrong bytes or length without refusal          (would be caught only by the block CRC)
  BUG          any other panic (index out of bounds, overflow) or a timeout (unbounded loop)
usage: [FK=fk2] python3 tools/malformed_run.py SYNTHDIR [ids...]   (FK selects the constructor copy: fk = inventor dfs2, fk2 = with arena guard)
"""
import json
import os
import subprocess
import sys

C = "/home/user/mibz2/research/uc-intermediate/waves/W2/spi--check"
S = sys.argv[1]
ids = [int(x) for x in sys.argv[2:]] or list(range(1, 21))
env = dict(os.environ, UC_DATA=S, SPI_CRC="1", MALLOC_MMAP_THRESHOLD_="131072")
FK = os.environ.get("FK", "fk")
xd = f"{S}/synth-xp-{FK}"
os.makedirs(xd, exist_ok=True)
REF = {"G1* refusal": "refuse:G1*", "pieces refused": "refuse:pieces/psi-cover", "chase refused": "refuse:chase",
       "emit refused": "refuse:emit", "bits ": "refuse:bits outside the instantiated chase", "s.d as u32 <= stop && v >= 256": "refuse:V<256 or D>stop"}
rows = []
for i in ids:
    rec = dict(id=i, fk=FK)
    for build, tag in (("target/release", "chk"), ("target/unchecked/release", "unc")):
        if tag == "unc" and rec.get("con_chk") not in ("ok",):
            continue        # unchecked constructor only where the checked build ran clean
        try:
            p = subprocess.run([f"{C}/{FK}/{build}/spi-check-{FK}", "xport", xd + ("" if tag == "chk" else "-unc"), "synth", str(i)],
                               env=env, capture_output=True, text=True, timeout=60)
        except subprocess.TimeoutExpired:
            rec[f"con_{tag}"] = "BUG:timeout"
            continue
        if p.returncode != 0:
            rec[f"con_{tag}"] = "BUG:" + (p.stderr.strip().splitlines() or ["?"])[-1][:160]
            continue
        d = json.loads(p.stdout.strip().splitlines()[-1])
        if not d["admitted"]:
            rec[f"con_{tag}"] = "refuse:admission"
        elif d["refused"]:
            rec[f"con_{tag}"] = "refuse:MAXD/CAP/FCAP"
        else:
            rec[f"con_{tag}"] = "ok"
            rec.update({k: d[k] for k in ("V", "events", "pieces", "words", "max_word", "max_top", "own_exact", "covered_ok") if k in d})
        os.makedirs(xd + "-unc", exist_ok=True)
    if rec.get("con_chk") == "ok":
        f = f"{xd}/synth-{i}.spi"
        rec["con_same_unc"] = open(f, "rb").read() == open(f"{xd}-unc/synth-{i}.spi", "rb").read()
        try:
            p = subprocess.run([f"{C}/ck/target/checked/release/spi-check-ck", "spi-b", f], env=env, capture_output=True, text=True, timeout=60)
            if p.returncode == 0 and '"exact":true' in p.stdout:
                rec["consumer"] = "exact"
            else:
                err = p.stderr
                cls = None
                for k, v in REF.items():
                    if k in err:
                        cls = v
                if cls is None and ("left == right" in err or '"exact":false' in p.stdout):
                    cls = "MISMATCH:" + (err.strip().splitlines() or ["exact false"])[-1][:160]
                msg = [l for l in err.splitlines() if l and not l.startswith(("vm_split", "note:", "thread"))]
                rec["consumer"] = cls or ("BUG:" + " | ".join(msg)[:200])
        except subprocess.TimeoutExpired:
            rec["consumer"] = "BUG:timeout"
    rows.append(rec)
    print(json.dumps(rec), flush=True)
