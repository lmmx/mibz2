#!/usr/bin/env python3
"""Reproduce the reviewed head's unsafe acceptances; no network, launches or writes.

Run from the repository root. These assertions describe defects in 61920d921b24,
not desired behaviour. After repair they must fail here and become refusal tests
in the production suite. The original frozen fixtures remain untouched.
"""

import datetime as dt
import importlib.util
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
spec = importlib.util.spec_from_file_location(
    "bootstrap_review_fixture", ROOT / "tests/test_swarm.py"
)
fixture = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fixture)
case = fixture.BootstrapRecoveryTests
case.setUpClass()
x = case()

# R1: a syntactically plausible digest is accepted without reading any evidence.
ledger = x.charged(x.verdict())
settled = x.m.bootstrap_settle_ledger(
    ledger, tag=x.TAG, attempt=1, outcome="retired", evidence="0" * 40, custodian=x.ME
)
assert settled["episodes"][0]["charges"][0]["state"] == "retired"
print("R1: nonexistent all-zero evidence marks the peer retired")

# R2: no existing-operation custody examination is performed. This malformed
# terminal peer is intentionally unknown; neither unknown nor unresolved is safe.
record = x.record()
record.update(
    custodian=x.ME,
    custody_mode="terminal",
    started=1,
    archived=0,
    unarchived=1,
    terminal_peers=[{"attempt": 1}],
)
assert x.verdict(record=record)["admit"]
print("R2: the same custodian with unresolved/unknown terminal custody is admitted")

# R3: closing at the deadline without relief permits the same root to be charged
# afresh by changing only the operation tag. A new episode requires actual prior
# relief as well as separately authorised operation/custody, not a renamed record.
refused = x.m.bootstrap_settle_ledger(
    ledger, tag=x.TAG, attempt=1, outcome="refused", evidence=None, custodian=x.ME
)
closed = x.m.bootstrap_close_ledger(
    refused,
    tag=x.TAG,
    reason="deadline",
    relieved=False,
    custodian=x.ME,
    t=x.t + dt.timedelta(hours=3),
)
later = x.t + dt.timedelta(hours=3)
later_record = x.record()
later_record["custody_deadline"] = x.m.stamp(later + dt.timedelta(hours=1))
restarted = x.verdict(ledger=closed, tag="20261202T150000Z-abcdef", record=later_record, t=later)
assert restarted["admit"] and restarted["attempt"] == 1
print("R3: identical unresolved root restarts at attempt 1 under a new operation tag")

# R4: diagnostic observation has no durable first-obstruction checkpoint. The
# first charge starts a new 120-minute clock even with one second left in the
# original operation, rather than consuming its existing bounded opportunity.
late_record = x.record(minutes=1 / 60)
verdict = x.verdict(record=late_record)
assert verdict["admit"]
charged = x.charged(verdict)
assert charged["episodes"][0]["custody_deadline"] > late_record["custody_deadline"]
print("R4: first charge starts a new two-hour deadline with one second left in the original run")

# R5: the workflow invokes this file directly, so unittest.main exits before the
# bootstrap class declaration. Discovery imports it and does exercise the tests.
source = (ROOT / "tests/test_swarm.py").read_text()
assert source.index('if __name__ == "__main__":') < source.index("class BootstrapRecoveryTests")
assert "python3 tests/test_swarm.py" in (ROOT / ".github/workflows/frontier.yml").read_text()
print("R5: CI's direct script invocation skips all BootstrapRecoveryTests")
