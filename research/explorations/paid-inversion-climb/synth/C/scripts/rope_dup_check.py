"""Instance-a duplicate check for seed pick seed-dyn-rope-elim-fused-sealwire (covered by climb instance b).

Re-runs instance b's witness (rope_elim.py, then rope_price.py) with every output redirected to OUTDIR
(default: a fresh temporary directory), so b's committed out/rope_elim.json and out/rope_price.json are
never written. It then asserts that both regenerated JSON files equal the committed ones and prints the
numbers that bind the pick: production match, exactness, unreferenced joins, the pooled counts, G_copy,
the forwarding terms, the any-deferral bound and every body's ceiling and estimate, x1 and held out.

Usage: python3 rope_dup_check.py [OUTDIR]     (about 3 s; Python 3 + numpy, build-free)
"""
import contextlib
import io
import json
import sys
import tempfile
import time
from pathlib import Path

SCR = Path(__file__).resolve().parent
sys.path.insert(0, str(SCR))
import rope_elim as E  # noqa: E402
import rope_price as P  # noqa: E402


def main():
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(tempfile.mkdtemp(prefix="rope_dup_"))
    out.mkdir(parents=True, exist_ok=True)
    E.HERE = out
    P.HERE = out
    times = {}
    for name, mod in (("rope_elim", E), ("rope_price", P)):
        t = time.time()
        buf = io.StringIO()
        sys.argv = [sys.argv[0]]  # rope_elim.main reads block selectors from argv: run all 16
        with contextlib.redirect_stdout(buf):
            mod.main()
        (out / "out" / f"{name}.txt").write_text(buf.getvalue())
        times[name] = time.time() - t
    same = {}
    for name in ("rope_elim.json", "rope_price.json"):
        a = json.loads((SCR / "out" / name).read_text())
        b = json.loads((out / "out" / name).read_text())
        same[name] = a == b
    print(f"outdir {out} | rope_elim {times['rope_elim']:.1f} s, rope_price {times['rope_price']:.1f} s")
    print(f"regenerated JSON equals committed: {same}")
    el = json.loads((out / "out/rope_elim.json").read_text())
    x1 = [r for r in el["blocks"] if r["tag"] == "x1"]
    print(f"production match x1: {sum(bool(r.get('production_match')) for r in x1)}/{len(x1)} blocks")
    ex = sum(bool(r["exact_rope_expansion"] and r["exact_band_words"] and r["mass_ok"]) for r in el["blocks"])
    print(f"exact (rope expansion, band words, mass): {ex}/{len(el['blocks'])} captures")
    for tag, agg in el["pooled"].items():
        print(f"[{tag} captures] steps {agg['steps']} joins {agg['puts']} put_bytes {agg['put_bytes']} "
              f"bands {agg['bands']} band_word_bytes {agg['band_word_bytes']} pure-rope visits "
              f"{agg['rules']['pure']['visits_all_bands']} unreferenced joins {agg['paths_zero_nodes']} "
              f"memo mispredicts {agg['memo_seal'].get('mispredicts')}")
    pr = json.loads((out / "out/rope_price.json").read_text())
    for tag, reg in pr["regimes"].items():
        fm = {k: round(v, 3) for k, v in reg["fwd_miss"].items()}
        bd = {k: round(v, 3) for k, v in reg["bounds"].items()}
        print(f"[{tag} ms x1-scaled] G_copy {reg['G_copy']:.3f} F_fwd {fm} seal credit {reg['seal_credit']:.3f}")
        print(f"   bounds {bd}")
        for n, v in reg["bodies"].items():
            ce, es = v.get("ceiling"), v.get("est")
            print(f"   {n}: ceiling {ce:.3f}" + (f" est {es:.3f}" if es is not None else ""))
    ok = all(same.values()) and ex == len(el["blocks"]) and all(r.get("production_match") for r in x1)
    print("DUPLICATE CHECK", "PASS" if ok else "FAIL")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
