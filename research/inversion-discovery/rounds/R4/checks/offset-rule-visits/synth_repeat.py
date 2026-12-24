"""Downstream check for the synthetic cases where RIF accepts wrongly: Open's no-settle finish does
out.truncate(min(d, n)); repeat(n, out) (out_tail_tour.rs:1951, open.rs:3247 = cyclic extension of the prefix).
Does repeat(n) of RIF's accepted short output equal the reference walk output (W^inf cut at n)?  The pf settle path
instead checks raw length and returns RetryFromRuns (out_tail_tour.rs:142-148).  usage: python3 synth_repeat.py"""
import json, sys
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R4/checks/offset-rule-visits")
import synth as S

rec = []
def check(tag, L, p, ref):
    lk, at, rr, ln, out = S.rif_run(L, p)
    n = len(L)
    o = out[:min(len(out), n)]
    rep = (o * (n // max(len(o), 1) + 1))[:n] if o else b""
    r = dict(case=tag, n=n, p=int(p), rif_accept=bool(ln["accept"]), rif_out_len=len(out),
             out_is_ref_prefix=bool(ref.tobytes()[:len(out)] == out),
             repeat_n_equals_reference=bool(rep == ref.tobytes()))
    print(json.dumps(r), flush=True)

# reuse the generators of synth.py by monkeypatching report
S.report = lambda tag, L, p, ref: check(tag, L, p, ref)
S.case_a()
S.case_b()
