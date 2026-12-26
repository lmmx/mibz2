"""Reconcile: for SPI1 files whose checked-consumer run stops at the HARNESS assertion fin == final_n (consumer
main.rs:1284; final_n is written by the constructor's xport from the oracle T), rewrite final_n to the consumer's own
wired length (the assertion's left side) and rerun, so that the production guards after wiring (chase, emit) decide.
usage: python3 w2_patch_final_n.py SYNTHDIR ID..."""
import os, re, struct, subprocess, sys
S = sys.argv[1]; CK = "/home/user/mibz2/research/uc-intermediate/waves/W2/spi--check/ck/target/checked/release/spi-check-ck"
env = dict(os.environ, UC_DATA=S, SPI_CRC="1", MALLOC_MMAP_THRESHOLD_="131072")
os.makedirs(f"{S}/patched", exist_ok=True)
for cid in sys.argv[2:]:
    f = f"{S}/synth-xp-fk2/synth-{cid}.spi"
    p = subprocess.run([CK, "spi-b", f], env=env, capture_output=True, text=True)
    m = re.search(r"main.rs:(\d+):\d+:\nassertion `left == right` failed\n  left: (\d+)\n right: (\d+)", p.stderr)
    if not m:
        print(f"case {cid}: no final_n assertion; consumer stderr tail: {p.stderr.strip().splitlines()[-1:]}"); continue
    b = bytearray(open(f, "rb").read()); assert b[:4] == b"SPI1"
    struct.pack_into("<Q", b, 4 + 6 * 8, int(m.group(2))); g = f"{S}/patched/synth-{cid}.spi"; open(g, "wb").write(b)
    q = subprocess.run([CK, "spi-b", g], env=env, capture_output=True, text=True)
    last = [l for l in q.stderr.splitlines() if "refused" in l or "panicked" in l or "left" in l]
    print(f"case {cid}: harness assert at main.rs:{m.group(1)} wired fin {m.group(2)} vs oracle final_n {m.group(3)}; "
          f"with final_n := fin -> exit {q.returncode}, {last[-1] if last else q.stdout.strip()[-120:]}")
