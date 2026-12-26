"""Checker's own runner: fk2 checked + unchecked xport (bytes compared) -> ck checked consumer; if the consumer stops
at the harness-only assertion fin == final_n (oracle value from T), rewrite header final_n (u64 at byte 4 + 6*8) to the
consumer's own wired length and rerun once. Sequential, one process at a time.
usage: python3 -I run_body.py UC_DATA_DIR OUTDIR ID..."""
import json, os, re, struct, subprocess, sys
C = "/home/user/mibz2/research/uc-intermediate/waves/W2/spi--check"
D, O = sys.argv[1], sys.argv[2]; os.makedirs(f"{O}/chk", exist_ok=True); os.makedirs(f"{O}/unc", exist_ok=True)
env = dict(os.environ, UC_DATA=D, SPI_CRC="1", MALLOC_MMAP_THRESHOLD_="131072")
CK = f"{C}/ck/target/checked/release/spi-check-ck"
for cid in sys.argv[3:]:
    res = {"id": int(cid)}
    for tag, b in (("chk", "target/release"), ("unc", "target/unchecked/release")):
        p = subprocess.run([f"{C}/fk2/{b}/spi-check-fk2", "xport", f"{O}/{tag}", "synth", cid], env=env, capture_output=True, text=True, timeout=120)
        res[f"fk2_{tag}_exit"] = p.returncode
        if p.returncode == 0:
            d = json.loads(p.stdout.strip().splitlines()[-1])
            res[f"fk2_{tag}"] = {k: d.get(k) for k in ("admitted", "refused", "V", "events", "pieces", "words", "covered_ok", "own_exact", "final_n")}
    f = f"{O}/chk/synth-{cid}.spi"
    if os.path.exists(f) and os.path.exists(f"{O}/unc/synth-{cid}.spi"):
        res["chk_eq_unc"] = open(f, "rb").read() == open(f"{O}/unc/synth-{cid}.spi", "rb").read()
        q = subprocess.run([CK, "spi-b", f], env=env, capture_output=True, text=True, timeout=120)
        err = [l for l in q.stderr.splitlines() if l and not l.startswith(("vm_split", "note:", "fails"))]
        res["ck_exit"] = q.returncode; res["ck_stdout_exact"] = '"exact":true' in q.stdout; res["ck_stderr"] = err[:4]
        m = re.search(r"main.rs:(\d+):\d+:\nassertion `left == right` failed\n  left: (\d+)\n right: (\d+)", q.stderr)
        if m and m.group(1) == "1284":
            b = bytearray(open(f, "rb").read()); assert b[:4] == b"SPI1"
            struct.pack_into("<Q", b, 4 + 6 * 8, int(m.group(2))); os.makedirs(f"{O}/patched", exist_ok=True); g = f"{O}/patched/synth-{cid}.spi"; open(g, "wb").write(b)
            q2 = subprocess.run([CK, "spi-b", g], env=env, capture_output=True, text=True, timeout=120)
            res["patched"] = {"wired_fin": int(m.group(2)), "oracle_final_n": int(m.group(3)), "exit": q2.returncode,
                              "stderr": [l for l in q2.stderr.splitlines() if l and not l.startswith(("vm_split", "note:", "fails"))][:3]}
    print(json.dumps(res), flush=True)
