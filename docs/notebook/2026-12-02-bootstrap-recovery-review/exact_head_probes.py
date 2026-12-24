"""Exact-head probes of the repaired bootstrap boundaries (independent review of #2291 at 7c6aa2ab).

Run from the repository root:
    python3 docs/notebook/2026-12-02-bootstrap-recovery-review/exact_head_probes.py
Every line prints a refusal (False or refused) except the +89m control, which admits (True).
It reuses the BootstrapRecoveryTests fixtures; it is hermetic and writes nothing.
"""

import sys, datetime as dt, unittest

sys.path.insert(0, "tests")
import test_swarm as T

C = T.BootstrapRecoveryTests
C.setUpClass()
x = C("test_motivating_1982_deadlock_admits_one_independent_take_review")
m, t = x.m, x.t
res = {}
# (a) reworded root, same dependency, after unrelieved closure under another tag
v = x.verdict()
led = x.charged(v)
led = m.bootstrap_settle_ledger(led, tag=x.TAG, attempt=1, outcome="refused", custodian=x.ME)
led = m.bootstrap_close_ledger(
    led, tag=x.TAG, reason="deadline", relieved=False, custodian=x.ME, t=t + dt.timedelta(hours=3)
)
v2 = x.verdict(
    tag="OTHER-TAG",
    root=f"admission-deadlock:1982:{x.H}",
    ledger=led,
    record={**x.record(), "custody_deadline": m.stamp(t + dt.timedelta(hours=6))},
    t=t + dt.timedelta(hours=3, minutes=1),
)
v2b = x.verdict(
    tag="OTHER-TAG",
    root=x.ROOT,
    ledger=led,
    t=t + dt.timedelta(hours=3, minutes=1),
    record={**x.record(), "custody_deadline": m.stamp(t + dt.timedelta(hours=6))},
)
res["a reworded root after unrelieved close"] = (v2["admit"], v2["reason"][:110])
res["a same root new tag, new head"] = (v2b["admit"], v2b["reason"][:110])
# (b) window: checkpoint at t, charge at t+91m (inside final 30 of 120) refused
rec = {**x.record(), "custody_deadline": m.stamp(t + dt.timedelta(hours=5))}
v = x.verdict(record=rec)
cp = m.bootstrap_apply(None, v, tag=x.TAG, custodian=x.ME, t=t, nonce="c", checkpoint=True)
late = x.verdict(record=rec, ledger=cp, t=t + dt.timedelta(minutes=91))
ok = x.verdict(record=rec, ledger=cp, t=t + dt.timedelta(minutes=89))
res["b charge at +91m after checkpoint"] = (late["admit"], late["reason"][:90])
res["b charge at +89m after checkpoint"] = (ok["admit"],)
# (c) receipt naming custodian's own checkout
led = x.charged(x.verdict())
r = x.receipt(1)
r["instance"] = x.ME
try:
    m.bootstrap_settle_ledger(
        led, tag=x.TAG, attempt=1, outcome="retired", custodian=x.ME, receipt=r
    )
    res["c own-checkout receipt"] = "ACCEPTED"
except Exception as e:
    res["c own-checkout receipt"] = ("refused", str(e)[:70])
# (d) receipt predating charge
r = x.receipt(1, at=t - dt.timedelta(minutes=1))
try:
    m.bootstrap_settle_ledger(
        led, tag=x.TAG, attempt=1, outcome="retired", custodian=x.ME, receipt=r
    )
    res["d predating receipt"] = "ACCEPTED"
except Exception as e:
    res["d predating receipt"] = ("refused", str(e)[:70])
# (e) settle by a different custodian
try:
    m.bootstrap_settle_ledger(led, tag=x.TAG, attempt=1, outcome="refused", custodian=x.OTHER)
    res["e other custodian settles"] = "ACCEPTED"
except Exception as e:
    res["e other custodian settles"] = ("refused", str(e)[:60])
# (f) a second open episode under another tag while first open with no outstanding peer
led2 = m.bootstrap_apply(
    None, x.verdict(), tag=x.TAG, custodian=x.ME, t=t, nonce="c", checkpoint=True
)
v3 = x.verdict(tag="OTHER-TAG", ledger=led2)
res["f concurrent second episode"] = (v3["admit"], v3["reason"][:80])
# (g) participants unknown / headroom zero
res["g participants None"] = x.verdict(participants=None)["admit"]
res["g headroom 0"] = x.verdict(headroom=0)["admit"]
for k, v in res.items():
    print(k, "->", v)
