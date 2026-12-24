# ruff: noqa: D101, D102, D103
"""Frozen fixtures for decentralised dependency continuations (claim continuation-runbook).

Frozen before the implementation in `frontier/tools/continuation.py` existed. Each class maps
to one numbered clause of the claim's stop_test. Everything here is hermetic: an in-memory
compare-and-swap store, fake clocks and scripted probes, plus one temporary bare Git remote
for the real `refs/heads/wait/*` store. Nothing touches the real origin.
"""

from __future__ import annotations

import importlib.util
import pathlib
import subprocess
import sys
import tempfile
import threading
import unittest

REPO_ROOT = pathlib.Path(__file__).resolve().parents[1]
SRC = REPO_ROOT / "frontier" / "tools" / "continuation.py"

_spec = importlib.util.spec_from_file_location("continuation", SRC)
cont = importlib.util.module_from_spec(_spec)
sys.modules["continuation"] = cont
_spec.loader.exec_module(cont)

T0 = 1_800_000_000  # a fixed epoch second; every clock below starts here
SHA_A = "a" * 40
SHA_B = "b" * 40
SHA_C = "c" * 40


class FakeClock:
    """Virtual time: `sleep` advances instantly; each watcher may own its own clock."""

    def __init__(self, t=T0):
        self.t = t
        self.sleeps = []

    def now(self):
        return self.t

    def sleep(self, s):
        self.sleeps.append(s)
        self.t += s


class Script:
    """A probe whose answer depends on its clock: [(from_t, Observation)], last match wins."""

    def __init__(self, clock, steps):
        self.clock = clock
        self.steps = steps
        self.calls = 0

    def __call__(self, dep):
        self.calls += 1
        out = cont.Observation("waiting")
        for t, obs in self.steps:
            if self.clock.now() >= t:
                out = obs
        return out


def obs(state, at=None, detail="", value=None):
    return cont.Observation(state, authoritative_at=at, detail=detail, value=value)


class CountingStore(cont.MemoryStore):
    """MemoryStore that counts writes, to bound per-poll churn."""

    def __init__(self):
        super().__init__()
        self.writes = 0

    def cas(self, key, expected, record):
        ok, tok = super().cas(key, expected, record)
        if ok:
            self.writes += 1
        return ok, tok


# (1) two or more independent chains wait and resume concurrently, no global watcher
class TestIndependentChains(unittest.TestCase):
    def test_two_chains_wait_and_resume_concurrently(self):
        store = cont.MemoryStore()
        cont.declare(
            store,
            "release-0-5-18",
            "await-preflight-merge",
            f"merged:1256@{SHA_A}",
            next_text="queue preflight",
            critical=True,
            priority=1,
            by="a",
            clock=FakeClock(),
        )
        cont.declare(
            store,
            "bench-x",
            "await-ci",
            f"pr:1400@{SHA_B}",
            next_text="merge",
            priority=3,
            by="b",
            clock=FakeClock(),
        )
        results = {}

        def run(key, session, ready_at):
            clock = FakeClock()
            probe = Script(clock, [(T0 + ready_at, obs("ready", at=T0 + ready_at))])
            results[key] = cont.watch(
                store, key, session=session, holder=session, probe=probe, clock=clock, timeout=3600
            )

        th = [
            threading.Thread(target=run, args=("release-0-5-18--await-preflight-merge", "s1", 120)),
            threading.Thread(target=run, args=("bench-x--await-ci", "s2", 600)),
        ]
        for t in th:
            t.start()
        for t in th:
            t.join()
        self.assertEqual(results["release-0-5-18--await-preflight-merge"].outcome, "ready")
        self.assertEqual(results["bench-x--await-ci"].outcome, "ready")
        for key in results:
            self.assertEqual(store.get(key)[1]["state"], "ready")

    def test_no_global_lease_or_singleton(self):
        text = SRC.read_text()
        code = "\n".join(l for l in text.splitlines() if not l.lstrip().startswith(("#", '"')))
        for word in ("global_lease", "watcher_lease", "elect_", "leader_", "dispatch("):
            self.assertNotIn(word, code)
        # every lock is per continuation key: the store has no key that is not a continuation
        store = cont.MemoryStore()
        cont.declare(store, "c1", "a1", "manual:x", by="a", clock=FakeClock())
        self.assertEqual(sorted(store.list()), ["c1--a1"])


# (2) competing peers on one continuation: one active waiter, one executor, expiry recovery
class TestDeduplication(unittest.TestCase):
    def setUp(self):
        self.store = cont.MemoryStore()
        self.clock = FakeClock()
        cont.declare(self.store, "c", "gate", f"pr:9@{SHA_A}", by="a", clock=self.clock)
        self.key = "c--gate"

    def test_second_waiter_does_not_wait(self):
        ok, _ = cont.acquire_waiter(self.store, self.key, "s1", "h1", self.clock)
        self.assertTrue(ok)
        probe = Script(self.clock, [])
        r = cont.watch(
            self.store,
            self.key,
            session="s2",
            holder="h2",
            probe=probe,
            clock=self.clock,
            timeout=600,
        )
        self.assertEqual(r.outcome, "duplicate")
        self.assertEqual(probe.calls, 0)

    def test_expired_waiter_is_recoverable(self):
        cont.acquire_waiter(self.store, self.key, "s1", "h1", self.clock, ttl=60)
        self.clock.t += 61
        probe = Script(self.clock, [(T0, obs("ready", at=T0))])
        r = cont.watch(
            self.store,
            self.key,
            session="s2",
            holder="h2",
            probe=probe,
            clock=self.clock,
            timeout=600,
        )
        self.assertEqual(r.outcome, "ready")

    def test_only_one_peer_acquires_execution(self):
        probe = Script(self.clock, [(T0, obs("ready", at=T0))])
        cont.watch(
            self.store,
            self.key,
            session="s1",
            holder="h1",
            probe=probe,
            clock=self.clock,
            timeout=60,
        )
        wins = []

        def go(s):
            wins.append(
                cont.resume(self.store, self.key, session=s, by=s, probe=probe, clock=self.clock).ok
            )

        th = [threading.Thread(target=go, args=(f"p{i}",)) for i in range(8)]
        for t in th:
            t.start()
        for t in th:
            t.join()
        self.assertEqual(sum(wins), 1)

    def test_abandoned_acquisition_expires_to_ready(self):
        probe = Script(self.clock, [(T0, obs("ready", at=T0))])
        cont.watch(
            self.store,
            self.key,
            session="s1",
            holder="h1",
            probe=probe,
            clock=self.clock,
            timeout=60,
        )
        self.assertTrue(
            cont.resume(
                self.store, self.key, session="p1", by="p1", probe=probe, clock=self.clock, ttl=300
            ).ok
        )
        self.assertFalse(
            cont.resume(
                self.store, self.key, session="p2", by="p2", probe=probe, clock=self.clock
            ).ok
        )
        self.clock.t += 301
        self.assertTrue(
            cont.resume(
                self.store, self.key, session="p2", by="p2", probe=probe, clock=self.clock
            ).ok
        )

    def test_duplicate_declare_refused(self):
        with self.assertRaises(cont.ContinuationError):
            cont.declare(self.store, "c", "gate", f"pr:9@{SHA_A}", by="b", clock=self.clock)


# (3) exact-pin readiness wakes; stale/VOID/unread never PASS; changed head and independence
class TestPinsAndJudgement(unittest.TestCase):
    def setUp(self):
        self.store = cont.MemoryStore()
        self.clock = FakeClock()

    def test_evidence_ready_is_not_pass(self):
        cont.declare(
            self.store,
            "r",
            "readback",
            f"evidence:bench-release-preflight@{SHA_A}",
            by="a",
            clock=self.clock,
        )
        probe = Script(self.clock, [(T0, obs("ready", at=T0, detail="returned-unread"))])
        r = cont.watch(
            self.store,
            "r--readback",
            session="s",
            holder="h",
            probe=probe,
            clock=self.clock,
            timeout=60,
        )
        self.assertEqual(r.outcome, "ready")
        rec = self.store.get("r--readback")[1]
        self.assertNotIn("disposition", rec)
        self.assertNotEqual(rec["state"], "done")
        with self.assertRaises(cont.ContinuationError):
            cont.done(self.store, "r--readback", session="s", disposition="", clock=self.clock)

    def test_pin_parse_requires_exact_sha(self):
        with self.assertRaises(cont.ContinuationError):
            cont.parse_dep("pr:12@abcdef")
        with self.assertRaises(cont.ContinuationError):
            cont.parse_dep("evidence:bench-x@" + "a" * 39)
        self.assertEqual(cont.parse_dep(f"merged:12@{SHA_A}"), ("merged", {"pr": 12, "sha": SHA_A}))

    def test_evidence_probe_ignores_other_pins(self):
        bundles = [{"pin": SHA_B, "rel": "x/old.tar.gz", "commit": "e" * 40, "at": T0}]
        probe = cont.evidence_probe_from(lambda recipe: bundles)
        self.assertEqual(probe(("evidence", {"recipe": "bench-x", "sha": SHA_A})).state, "waiting")
        bundles.append({"pin": SHA_A, "rel": "x/new.tar.gz", "commit": "f" * 40, "at": T0 + 5})
        o = probe(("evidence", {"recipe": "bench-x", "sha": SHA_A}))
        self.assertEqual((o.state, o.authoritative_at), ("ready", T0 + 5))
        self.assertIn("unread", o.detail)

    def test_evidence_probe_unavailable_is_unknown(self):
        def boom(recipe):
            raise OSError("no evidence branch")

        probe = cont.evidence_probe_from(boom)
        self.assertEqual(probe(("evidence", {"recipe": "bench-x", "sha": SHA_A})).state, "unknown")

    def test_changed_head_supersedes(self):
        pr = {"state": "open", "merged": False, "head": {"sha": SHA_B}}
        probe = cont.pr_probe_from(lambda n: pr, lambda sha: ("success", T0))
        self.assertEqual(probe(("pr", {"pr": 5, "sha": SHA_A})).state, "superseded")
        cont.declare(self.store, "c", "ci", f"pr:5@{SHA_A}", by="a", clock=self.clock)
        r = cont.watch(
            self.store, "c--ci", session="s", holder="h", probe=probe, clock=self.clock, timeout=60
        )
        self.assertEqual(r.outcome, "superseded")
        self.assertFalse(
            cont.resume(self.store, "c--ci", session="p", by="p", probe=probe, clock=self.clock).ok
        )

    def test_pr_green_and_red(self):
        pr = {"state": "open", "merged": False, "head": {"sha": SHA_A}}
        checks = {"v": ("pending", None)}
        probe = cont.pr_probe_from(lambda n: pr, lambda sha: checks["v"])
        dep = ("pr", {"pr": 5, "sha": SHA_A})
        self.assertEqual(probe(dep).state, "waiting")
        checks["v"] = ("failure", T0 + 9)
        self.assertEqual(probe(dep).state, "failed")
        checks["v"] = ("success", T0 + 10)
        o = probe(dep)
        self.assertEqual((o.state, o.authoritative_at), ("ready", T0 + 10))

    def test_merged_probe(self):
        pr = {
            "state": "closed",
            "merged": True,
            "head": {"sha": SHA_A},
            "merged_at": "2026-11-28T10:00:00Z",
        }
        probe = cont.pr_probe_from(lambda n: pr, lambda sha: ("success", T0))
        o = probe(("merged", {"pr": 5, "sha": SHA_A}))
        self.assertEqual(o.state, "ready")
        self.assertIsNotNone(o.authoritative_at)
        pr2 = {"state": "closed", "merged": False, "head": {"sha": SHA_A}}
        probe2 = cont.pr_probe_from(lambda n: pr2, lambda sha: ("success", T0))
        self.assertEqual(probe2(("merged", {"pr": 5, "sha": SHA_A})).state, "superseded")

    def test_independent_review_respected(self):
        cont.declare(
            self.store,
            "c",
            "review",
            f"pr:5@{SHA_A}",
            by="author-x",
            independent=True,
            clock=self.clock,
        )
        probe = Script(self.clock, [(T0, obs("ready", at=T0))])
        cont.watch(
            self.store,
            "c--review",
            session="s",
            holder="h",
            probe=probe,
            clock=self.clock,
            timeout=60,
        )
        self.assertFalse(
            cont.resume(
                self.store, "c--review", session="s1", by="author-x", probe=probe, clock=self.clock
            ).ok
        )
        self.assertTrue(
            cont.resume(
                self.store,
                "c--review",
                session="s2",
                by="reviewer-y",
                probe=probe,
                clock=self.clock,
            ).ok
        )

    def test_resume_revalidates_pin(self):
        cont.declare(self.store, "c", "ci", f"pr:5@{SHA_A}", by="a", clock=self.clock)
        p1 = Script(self.clock, [(T0, obs("ready", at=T0))])
        cont.watch(
            self.store, "c--ci", session="s", holder="h", probe=p1, clock=self.clock, timeout=60
        )
        p2 = Script(self.clock, [(T0, obs("superseded", detail="head moved"))])
        r = cont.resume(self.store, "c--ci", session="p", by="p", probe=p2, clock=self.clock)
        self.assertFalse(r.ok)
        self.assertEqual(self.store.get("c--ci")[1]["state"], "superseded")


# (4) stable read-only ordering; conflicts and unknown state do not suppress other work
class TestView(unittest.TestCase):
    def test_order_and_classes(self):
        store = cont.MemoryStore()
        c = FakeClock()
        cont.declare(store, "p3-old", "a", "manual:x", priority=3, by="x", clock=c)
        c.t += 10
        cont.declare(store, "p1-crit", "a", "manual:x", priority=1, critical=True, by="x", clock=c)
        c.t += 10
        cont.declare(store, "p1-plain", "a", "manual:x", priority=1, by="x", clock=c)
        cont.declare(store, "p2-i9", "a", "manual:x", priority=2, by="x", clock=c)
        cont.declare(store, "p2-held", "a", "manual:x", priority=2, by="x", clock=c)
        cont.declare(store, "p2-owner", "a", "manual:x", priority=2, by="x", clock=c)
        cont.declare(store, "p2-unk", "a", "manual:x", priority=2, by="x", clock=c)
        for k in list(store.list()):
            tok, rec = store.get(k)
            if k != "p2-unk--a":
                rec["state"] = "ready"
                rec["ready_observed"] = rec["declared_at"]
            store.cas(k, tok, rec)
        claims = {"p2-i9": {"needs": ["shell", "i9"]}, "p2-owner": {"needs_louis": "decide"}}
        holds = {"p2-held": {"holder": "other", "live": True}}
        rows = cont.view(
            store,
            clock=c,
            claims=claims,
            holds=holds,
            can={"shell", "repo-write"},
            probe=lambda dep: obs("unknown", detail="remote unavailable"),
        )
        order = [r["key"] for r in rows]
        cls = {r["key"]: r["class"] for r in rows}
        self.assertEqual(cls["p2-i9--a"], "capability-blocked")
        self.assertEqual(cls["p2-owner--a"], "owner-blocked")
        self.assertEqual(cls["p2-held--a"], "held")
        self.assertEqual(cls["p2-unk--a"], "unknown")
        self.assertEqual(cls["p1-crit--a"], "ready")
        ready = [r["key"] for r in rows if r["class"] == "ready"]
        self.assertEqual(ready, ["p1-crit--a", "p1-plain--a", "p3-old--a"])
        self.assertEqual(order[0], "p1-crit--a")
        # deterministic
        rows2 = cont.view(
            store,
            clock=c,
            claims=claims,
            holds=holds,
            can={"shell", "repo-write"},
            probe=lambda dep: obs("unknown"),
        )
        self.assertEqual([r["key"] for r in rows2], order)

    def test_view_is_read_only(self):
        store = CountingStore()
        c = FakeClock()
        cont.declare(store, "a", "b", "manual:x", by="x", clock=c)
        w = store.writes
        cont.view(store, clock=c, probe=lambda dep: obs("ready", at=T0))
        self.assertEqual(store.writes, w)

    def test_tie_break_is_stable_key(self):
        store = cont.MemoryStore()
        c = FakeClock()
        for cid in ("zeta", "alpha", "mid"):
            cont.declare(store, cid, "a", "manual:x", priority=2, by="x", clock=c)
            tok, rec = store.get(f"{cid}--a")
            rec["state"] = "ready"
            rec["ready_observed"] = T0
            store.cas(f"{cid}--a", tok, rec)
        rows = cont.view(store, clock=c)
        self.assertEqual([r["key"] for r in rows], ["alpha--a", "mid--a", "zeta--a"])


# (5) bounded task-local wait: fake clock, backoff, timeout handback, no per-poll churn
class TestBoundedWait(unittest.TestCase):
    def test_backoff_bounds_and_no_churn(self):
        store = CountingStore()
        clock = FakeClock()
        cont.declare(store, "c", "a", f"pr:1@{SHA_A}", by="x", clock=clock)
        w0 = store.writes
        probe = Script(clock, [(T0 + 3 * 3600, obs("ready", at=T0 + 3 * 3600))])
        r = cont.watch(
            store,
            "c--a",
            session="s",
            holder="h",
            probe=probe,
            clock=clock,
            timeout=4 * 3600,
            interval=45,
            max_interval=300,
            waiter_ttl=1800,
        )
        self.assertEqual(r.outcome, "ready")
        self.assertGreaterEqual(min(clock.sleeps), 30)
        self.assertLessEqual(clock.sleeps[0], 60)
        self.assertLessEqual(max(clock.sleeps), 300)
        # writes: acquire + one renewal per ttl/2 at most + the transition; never one per poll
        self.assertLess(store.writes - w0, probe.calls)
        self.assertLessEqual(store.writes - w0, 2 + (3 * 3600) // 900 + 1)

    def test_timeout_hands_back_with_predicate(self):
        store = cont.MemoryStore()
        clock = FakeClock()
        cont.declare(store, "c", "a", f"pr:1@{SHA_A}", next_text="merge it", by="x", clock=clock)
        r = cont.watch(
            store,
            "c--a",
            session="s",
            holder="h",
            probe=Script(clock, []),
            clock=clock,
            timeout=600,
        )
        self.assertEqual(r.outcome, "timeout")
        rec = store.get("c--a")[1]
        self.assertEqual(rec["state"], "waiting")
        self.assertEqual(rec["dep"], f"pr:1@{SHA_A}")
        self.assertEqual(rec["next"], "merge it")
        self.assertFalse(cont.waiter_live(rec, clock.now()))

    def test_unknown_keeps_waiting_and_reports(self):
        store = cont.MemoryStore()
        clock = FakeClock()
        cont.declare(store, "c", "a", f"pr:1@{SHA_A}", by="x", clock=clock)
        r = cont.watch(
            store,
            "c--a",
            session="s",
            holder="h",
            probe=Script(clock, [(T0, obs("unknown", detail="api down"))]),
            clock=clock,
            timeout=300,
        )
        self.assertEqual(r.outcome, "timeout")
        self.assertIn("unknown", r.detail)

    def test_watch_returns_once_per_change(self):
        """The model sees one return per meaningful change, not one per poll."""
        store = cont.MemoryStore()
        clock = FakeClock()
        cont.declare(store, "c", "a", f"pr:1@{SHA_A}", by="x", clock=clock)
        probe = Script(clock, [(T0 + 900, obs("ready", at=T0 + 900))])
        r = cont.watch(
            store, "c--a", session="s", holder="h", probe=probe, clock=clock, timeout=7200
        )
        self.assertEqual(r.outcome, "ready")
        self.assertGreater(probe.calls, 3)
        self.assertEqual(r.polls, probe.calls)

    def test_no_path_or_queue_locks(self):
        text = SRC.read_text()
        self.assertNotIn("queue.lock", text)
        self.assertNotIn("refs/heads/hold/", text.replace("reads refs/heads/hold/", ""))
        self.assertNotIn("frontier-admission", text)


# (6) one chain advances several sequential gates while another progresses independently
class TestSequentialGates(unittest.TestCase):
    def test_release_chain_replay_alongside_ci_chain(self):
        """Replay of the v0.5.18 dependency chain beside an unrelated CI chain."""
        store = cont.MemoryStore()
        gates = [
            ("review-preflight", f"pr:1256@{SHA_A}"),
            ("merge-preflight", f"merged:1256@{SHA_A}"),
            ("queue-recalibration", f"ref:refs/tags/ready/recalibrate-0518@{SHA_B}"),
            ("read-recalibration", f"evidence:recalibrate-0518@{SHA_B}"),
            ("publish", f"ref:refs/tags/v0.5.18@{SHA_C}"),
        ]
        log = []
        lock = threading.Lock()

        def release_chain():
            clock = FakeClock()
            cont.declare(
                store,
                "release-0-5-18",
                gates[0][0],
                gates[0][1],
                critical=True,
                priority=1,
                by="rel",
                clock=clock,
            )
            for i, (action, dep) in enumerate(gates):
                key = f"release-0-5-18--{action}"
                probe = Script(clock, [(clock.now() + 200, obs("ready", at=clock.now() + 200))])
                r = cont.watch(
                    store, key, session="rel", holder="rel", probe=probe, clock=clock, timeout=3600
                )
                assert r.outcome == "ready", r
                assert cont.resume(store, key, session="rel", by="rel", probe=probe, clock=clock).ok
                nxt = gates[i + 1] if i + 1 < len(gates) else None
                cont.done(
                    store,
                    key,
                    session="rel",
                    disposition=f"{action} handled",
                    clock=clock,
                    next_action=nxt[0] if nxt else None,
                    next_dep=nxt[1] if nxt else None,
                    critical=True,
                    priority=1,
                )
                with lock:
                    log.append(("rel", action))

        def ci_chain():
            clock = FakeClock()
            cont.declare(
                store, "bench-y", "ci", f"pr:1401@{SHA_C}", priority=3, by="ci", clock=clock
            )
            probe = Script(clock, [(T0 + 50, obs("ready", at=T0 + 50))])
            r = cont.watch(
                store,
                "bench-y--ci",
                session="ci",
                holder="ci",
                probe=probe,
                clock=clock,
                timeout=3600,
            )
            assert r.outcome == "ready"
            assert cont.resume(
                store, "bench-y--ci", session="ci", by="ci", probe=probe, clock=clock
            ).ok
            cont.done(store, "bench-y--ci", session="ci", disposition="merged", clock=clock)
            with lock:
                log.append(("ci", "ci"))

        th = [threading.Thread(target=release_chain), threading.Thread(target=ci_chain)]
        for t in th:
            t.start()
        for t in th:
            t.join(timeout=30)
        self.assertIn(("ci", "ci"), log)
        self.assertEqual([a for who, a in log if who == "rel"], [g[0] for g in gates])
        recs = store.list()
        for action, _ in gates:
            self.assertEqual(recs[f"release-0-5-18--{action}"][1]["state"], "done")
        first = recs["release-0-5-18--review-preflight"][1]
        self.assertEqual(first["next_key"], "release-0-5-18--merge-preflight")
        self.assertIn("next_started_at", first)

    def test_stalled_chain_does_not_block_other(self):
        store = cont.MemoryStore()
        c1, c2 = FakeClock(), FakeClock()
        cont.declare(store, "stuck", "a", "manual:never", by="x", clock=c1)
        cont.declare(store, "moving", "a", f"pr:2@{SHA_A}", by="y", clock=c2)
        out = {}
        t1 = threading.Thread(
            target=lambda: out.setdefault(
                "stuck",
                cont.watch(
                    store,
                    "stuck--a",
                    session="s1",
                    holder="h1",
                    probe=Script(c1, []),
                    clock=c1,
                    timeout=7200,
                ),
            )
        )
        t2 = threading.Thread(
            target=lambda: out.setdefault(
                "moving",
                cont.watch(
                    store,
                    "moving--a",
                    session="s2",
                    holder="h2",
                    probe=Script(c2, [(T0 + 60, obs("ready", at=T0 + 60))]),
                    clock=c2,
                    timeout=7200,
                ),
            )
        )
        t1.start()
        t2.start()
        t1.join()
        t2.join()
        self.assertEqual(out["moving"].outcome, "ready")
        self.assertEqual(out["stuck"].outcome, "timeout")


# (7) timing: authoritative vs observed ready, acquire, completion, next start; restart-safe
class TestTimings(unittest.TestCase):
    def test_authoritative_and_observed(self):
        store = cont.MemoryStore()
        clock = FakeClock()
        cont.declare(store, "c", "a", f"pr:1@{SHA_A}", by="x", clock=clock)
        probe = Script(clock, [(T0 + 100, obs("ready", at=T0 + 70))])
        cont.watch(store, "c--a", session="s", holder="h", probe=probe, clock=clock, timeout=3600)
        clock.t += 40
        cont.resume(store, "c--a", session="p", by="p", probe=probe, clock=clock)
        clock.t += 500
        cont.done(store, "c--a", session="p", disposition="merged", clock=clock)
        t = cont.timings(store.get("c--a")[1])
        self.assertEqual(t["ready_source"], "authoritative")
        self.assertEqual(t["ready_at"], T0 + 70)
        self.assertGreaterEqual(t["ready_observed"], T0 + 100)
        self.assertEqual(t["ready_to_acquire"], t["acquired_at"] - (T0 + 70))
        self.assertEqual(t["acquire_to_disposition"], 500)
        self.assertIsNone(t["disposition_to_next_start"])

    def test_unknown_is_not_invented(self):
        store = cont.MemoryStore()
        clock = FakeClock()
        cont.declare(store, "c", "a", "manual:x", by="x", clock=clock)
        t = cont.timings(store.get("c--a")[1])
        self.assertEqual(t["ready_source"], "unknown")
        self.assertIsNone(t["ready_at"])
        self.assertIsNone(t["ready_to_acquire"])
        probe = Script(clock, [(T0, obs("ready"))])  # no authoritative time
        cont.watch(store, "c--a", session="s", holder="h", probe=probe, clock=clock, timeout=60)
        t = cont.timings(store.get("c--a")[1])
        self.assertEqual(t["ready_source"], "observed")

    def test_first_observation_is_kept(self):
        store = cont.MemoryStore()
        clock = FakeClock()
        cont.declare(store, "c", "a", "manual:x", by="x", clock=clock)
        probe = Script(clock, [(T0 + 60, obs("ready"))])
        cont.watch(store, "c--a", session="s", holder="h", probe=probe, clock=clock, timeout=600)
        first = store.get("c--a")[1]["ready_observed"]
        clock.t += 1000
        cont.watch(store, "c--a", session="s2", holder="h2", probe=probe, clock=clock, timeout=60)
        self.assertEqual(store.get("c--a")[1]["ready_observed"], first)


def _git(cwd, *args):
    env = {
        "GIT_AUTHOR_NAME": "T",
        "GIT_AUTHOR_EMAIL": "t@example.invalid",
        "GIT_COMMITTER_NAME": "T",
        "GIT_COMMITTER_EMAIL": "t@example.invalid",
        "PATH": "/usr/bin:/bin:/usr/local/bin",
        "HOME": str(cwd),
    }
    return subprocess.run(
        ["git", "-C", str(cwd), *args], capture_output=True, text=True, env=env, check=True
    ).stdout.strip()


class TestGitRefStore(unittest.TestCase):
    """Real CAS on a temporary bare remote; restart reads the same state; only wait/ refs move."""

    def setUp(self):
        self.tmp = pathlib.Path(tempfile.mkdtemp())
        self.remote = self.tmp / "remote.git"
        _git(self.tmp, "init", "-q", "--bare", "-b", "master", str(self.remote))
        self.clones = []
        for name in ("a", "b"):
            d = self.tmp / name
            _git(self.tmp, "init", "-q", "-b", "master", str(d))
            _git(d, "remote", "add", "origin", str(self.remote))
            _git(d, "config", "user.name", "T")
            _git(d, "config", "user.email", "t@example.invalid")
            self.clones.append(d)

    def test_cas_restart_and_ref_scope(self):
        a = cont.GitRefStore(self.clones[0])
        clock = FakeClock()
        cont.declare(a, "c", "gate", f"pr:3@{SHA_A}", by="x", clock=clock)
        probe = Script(clock, [(T0 + 60, obs("ready", at=T0 + 30))])
        r = cont.watch(a, "c--gate", session="s", holder="h", probe=probe, clock=clock, timeout=600)
        self.assertEqual(r.outcome, "ready")
        b = cont.GitRefStore(self.clones[1])  # a fresh peer: "restart"
        tok, rec = b.get("c--gate")
        self.assertEqual(rec["state"], "ready")
        self.assertEqual(rec["ready_authoritative"], T0 + 30)
        # stale token loses
        ok, _ = b.cas("c--gate", "0" * 40, rec)
        self.assertFalse(ok)
        ok, _ = b.cas("c--gate", tok, rec)
        self.assertTrue(ok)
        ok, _ = a.cas("c--gate", tok, rec)
        self.assertFalse(ok)
        refs = _git(self.tmp, "--git-dir", str(self.remote), "for-each-ref", "--format=%(refname)")
        self.assertTrue(refs)
        for ref in refs.splitlines():
            self.assertTrue(ref.startswith("refs/heads/wait/"), ref)


class TestPushDiagnostics(unittest.TestCase):
    """Frozen before the fix (claim continuation-cas-push-diagnostics).

    A lease rejection on the target ref is a compare-and-swap loss and keeps its existing paths;
    any other push failure is an explicit, credential-safe error, never "already exists".
    """

    def setUp(self):
        self.tmp = pathlib.Path(tempfile.mkdtemp())
        self.remote = self.tmp / "remote.git"
        _git(self.tmp, "init", "-q", "--bare", "-b", "master", str(self.remote))
        self.clones = []
        for name in ("a", "b"):
            d = self.tmp / name
            _git(self.tmp, "init", "-q", "-b", "master", str(d))
            _git(d, "remote", "add", "origin", str(self.remote))
            _git(d, "config", "user.name", "T")
            _git(d, "config", "user.email", "t@example.invalid")
            self.clones.append(d)

    def _refs(self):
        out = _git(self.tmp, "--git-dir", str(self.remote), "for-each-ref", "--format=%(refname)")
        return set(out.splitlines())

    def _reject_all_pushes(self):
        hook = self.remote / "hooks" / "pre-receive"
        hook.write_text("#!/bin/sh\necho 'policy says no' >&2\nexit 1\n")
        hook.chmod(0o755)

    # (1) a genuine duplicate declaration keeps the existing refusal
    def test_declare_duplicate_still_refused(self):
        a = cont.GitRefStore(self.clones[0])
        b = cont.GitRefStore(self.clones[1])
        cont.declare(a, "c", "gate", "manual:x", by="x", clock=FakeClock())
        with self.assertRaisesRegex(cont.ContinuationError, "already exists"):
            cont.declare(b, "c", "gate", "manual:x", by="y", clock=FakeClock())

    # (2) a genuine lease conflict on a transition stays a CAS loss
    def test_transition_lease_conflict_is_cas_loss(self):
        a = cont.GitRefStore(self.clones[0])
        b = cont.GitRefStore(self.clones[1])
        clock = FakeClock()
        cont.declare(a, "c", "gate", "manual:x", by="x", clock=clock)
        r = cont.resume(a, "c--gate", session="s", by="p", clock=clock, manual=True)
        self.assertEqual(r.outcome, "acquired")
        stale_tok, rec = a.get("c--gate")
        ok, _ = b.cas("c--gate", stale_tok, dict(rec, last_detail="moved"))
        self.assertTrue(ok)
        self.assertEqual(a.cas("c--gate", stale_tok, rec), (False, None))

        class Stale(cont.GitRefStore):
            def get(self, key):
                return stale_tok, dict(rec)

        with self.assertRaisesRegex(cont.ContinuationError, "changed underneath"):
            cont.done(Stale(self.clones[0]), "c--gate", session="s", disposition="read it")

    # (3a) a rejecting hook with the target ref absent is not "already exists"
    def test_hook_rejection_on_declare_reports_push_error(self):
        self._reject_all_pushes()
        a = cont.GitRefStore(self.clones[0])
        with self.assertRaises(cont.ContinuationError) as cm:
            cont.declare(a, "c", "gate", "manual:x", by="x", clock=FakeClock())
        msg = str(cm.exception)
        self.assertNotIn("already exists", msg)
        self.assertIn("pre-receive hook declined", msg)
        self.assertIn("policy says no", msg)
        self.assertEqual(self._refs(), set())

    # (3b) the same failure on a transition raises instead of masquerading as a lost race
    def test_hook_rejection_on_transition_raises(self):
        a = cont.GitRefStore(self.clones[0])
        cont.declare(a, "c", "gate", "manual:x", by="x", clock=FakeClock())
        tok, rec = a.get("c--gate")
        self._reject_all_pushes()
        with self.assertRaisesRegex(cont.ContinuationError, "pre-receive hook declined"):
            a.cas("c--gate", tok, rec)
        self.assertEqual(a.get("c--gate")[0], tok)

    # (3c) an unreachable remote reports its transport error
    def test_unreachable_remote_reports_push_error(self):
        _git(self.clones[0], "remote", "set-url", "origin", str(self.tmp / "missing.git"))
        a = cont.GitRefStore(self.clones[0])
        with self.assertRaises(cont.ContinuationError) as cm:
            cont.declare(a, "c", "gate", "manual:x", by="x", clock=FakeClock())
        msg = str(cm.exception)
        self.assertNotIn("already exists", msg)
        self.assertIn("does not appear to be a git repository", msg)

    # (3d) diagnostics are bounded and never carry URL credentials
    def test_push_diagnostic_is_sanitised_and_bounded(self):
        raw = (
            "fatal: unable to access 'https://user:s3cr3t-token@example.invalid/r.git/': refused\n"
            "To https://x-access-token:ghs_abc123@example.invalid/r.git\n"
            "remote: \x1b[31mred\x1b[0m        \n" + "z" * 5000
        )
        out = cont.sanitise_push_diagnostic(raw)
        self.assertNotIn("s3cr3t", out)
        self.assertNotIn("ghs_abc123", out)
        self.assertNotIn("\x1b", out)
        self.assertIn("https://example.invalid/r.git", out)
        self.assertLessEqual(len(out), cont.PUSH_DIAGNOSTIC_LIMIT)


# (8) no spend, no dispatch, no merge/publish, no presence requirement
class TestAuthorityBounds(unittest.TestCase):
    def test_source_has_no_consequential_calls(self):
        text = SRC.read_text()
        for needle in (
            "merge_pull_request",
            "/merge",
            "workflow_dispatch",
            "dispatches",
            "create_session",
            "presence_",
            "git push origin master",
            "refs/heads/master:",
        ):
            self.assertNotIn(needle, text)

    def test_resume_prints_ordinary_reservation(self):
        store = cont.MemoryStore()
        clock = FakeClock()
        cont.declare(
            store, "c", "a", f"pr:1@{SHA_A}", next_text="merge under gates", by="x", clock=clock
        )
        probe = Script(clock, [(T0, obs("ready", at=T0))])
        cont.watch(store, "c--a", session="s", holder="h", probe=probe, clock=clock, timeout=60)
        r = cont.resume(store, "c--a", session="p", by="p", probe=probe, clock=clock)
        self.assertTrue(r.ok)
        self.assertIn("frontier.py", r.detail)
        self.assertIn("merge under gates", r.detail)


class TestViewAfterFreeze(unittest.TestCase):
    """Added after the freeze: a held row still reports its pin's probed state."""

    def test_held_row_reports_pin(self):
        store = cont.MemoryStore()
        c = FakeClock()
        cont.declare(store, "h", "a", f"pr:1@{SHA_A}", by="x", clock=c)
        rows = cont.view(
            store,
            clock=c,
            holds={"h": {"holder": "peer", "live": True}},
            probe=lambda dep: obs("waiting", detail="checks pending"),
        )
        self.assertEqual(rows[0]["class"], "held")
        self.assertIn("pin waiting: checks pending", rows[0]["detail"])

    def test_rerun_supersedes_earlier_failed_attempt(self):
        """Live finding on #1356: a re-run's old failed attempt stays listed at the head."""
        runs = [
            {
                "name": "x",
                "id": 2,
                "status": "completed",
                "conclusion": "success",
                "started_at": "2026-11-28T12:02:34Z",
                "completed_at": "2026-11-28T12:02:50Z",
            },
            {
                "name": "x",
                "id": 1,
                "status": "completed",
                "conclusion": "failure",
                "started_at": "2026-11-28T11:41:16Z",
                "completed_at": "2026-11-28T11:41:30Z",
            },
        ]
        st = {"state": "success", "statuses": [{"state": "success"}]}
        self.assertEqual(cont.summarise_checks(runs, st)[0], "success")
        self.assertEqual(cont.summarise_checks(runs[::-1][:1], st)[0], "failure")


class TestContinuationHardening(unittest.TestCase):
    """Regression tests for #1386 Defect #9 and #1385 B1/B2/M3/F5."""

    def test_b1_manual_resume_and_non_manual_refusal(self):
        store = cont.MemoryStore()
        clock = FakeClock()
        cont.declare(
            store,
            "c1",
            "hand",
            "manual:wait for human sign-off",
            next_text="proceed",
            by="author-a",
            independent=True,
            clock=clock,
        )
        # Without --manual, probe keeps it waiting (not-ready)
        r0 = cont.resume(
            store,
            "c1--hand",
            session="s1",
            by="peer-b",
            probe=cont.live_probe,
            clock=clock,
        )
        self.assertEqual(r0.outcome, "not-ready")
        self.assertIn("--manual", r0.detail)
        # Independent check still refuses author even with manual=True
        r_self = cont.resume(
            store,
            "c1--hand",
            session="s1",
            by="author-a",
            probe=cont.live_probe,
            clock=clock,
            manual=True,
        )
        self.assertEqual(r_self.outcome, "refused")
        # Independent peer acquires with manual=True and sees --session in done hint (M3)
        r_ok = cont.resume(
            store,
            "c1--hand",
            session="s-peer-1",
            by="peer-b",
            probe=cont.live_probe,
            clock=clock,
            manual=True,
        )
        self.assertEqual(r_ok.outcome, "acquired")
        self.assertIn("continuation.py done c1--hand --session s-peer-1 --disposition", r_ok.detail)
        # Non-manual pin refuses manual=True
        cont.declare(store, "c2", "ci", f"pr:7@{SHA_A}", by="author-a", clock=clock)
        r_bad = cont.resume(
            store,
            "c2--ci",
            session="s2",
            by="peer-b",
            probe=lambda _: obs("waiting"),
            clock=clock,
            manual=True,
        )
        self.assertEqual(r_bad.outcome, "refused")
        self.assertIn("manual:", r_bad.detail)

    def test_b2_resume_ttl_bounds(self):
        store = cont.MemoryStore()
        clock = FakeClock()
        cont.declare(store, "c1", "gate", "manual:go", by="a", clock=clock)
        for bad_ttl in (0, -60, float("nan"), float("inf"), cont.MAX_ACQUIRE_TTL + 1):
            with self.assertRaises(cont.ContinuationError):
                cont.resume(
                    store, "c1--gate", session="s1", by="b", clock=clock, ttl=bad_ttl, manual=True
                )
        # Upper boundary succeeds
        r = cont.resume(
            store,
            "c1--gate",
            session="s1",
            by="b",
            clock=clock,
            ttl=cont.MAX_ACQUIRE_TTL,
            manual=True,
        )
        self.assertEqual(r.outcome, "acquired")

    def test_m3_and_f5_next_step_and_iso_timings(self):
        store = cont.MemoryStore()
        clock = FakeClock()
        cont.declare(store, "c1", "gate", f"pr:1@{SHA_A}", by="a", clock=clock)
        probe = Script(clock, [(T0, obs("ready", at=T0))])
        r = cont.resume(store, "c1--gate", session="sess-42", by="peer", probe=probe, clock=clock)
        self.assertTrue(r.ok)
        self.assertIn("--session sess-42 --disposition", r.detail)
        self.assertEqual(cont._format_timing("declared_at", T0), f"{cont.iso(T0)} ({T0})")
        self.assertEqual(cont._format_timing("ready_to_acquire", 12), "12")

    def test_defect9_malformed_wait_refs_isolated_on_bare_remote(self):
        with tempfile.TemporaryDirectory() as td:
            tmp = pathlib.Path(td)
            remote = tmp / "remote.git"
            work = tmp / "work"
            subprocess.run(["git", "init", "--bare", str(remote)], check=True, capture_output=True)
            subprocess.run(
                ["git", "clone", str(remote), str(work)], check=True, capture_output=True
            )
            for args in (
                ("config", "user.name", "Test"),
                ("config", "user.email", "t@example.com"),
            ):
                subprocess.run(["git", "-C", str(work), *args], check=True, capture_output=True)

            store = cont.GitRefStore(repo=work, remote="origin")
            cont.declare(store, "good", "ci", "manual:ok", by="a", clock=FakeClock())

            def push_raw(ref, fname, payload: bytes):
                h = subprocess.run(
                    ["git", "-C", str(work), "hash-object", "-w", "--stdin"],
                    input=payload,
                    capture_output=True,
                    check=True,
                )
                blob = h.stdout.decode().strip()
                t = subprocess.run(
                    ["git", "-C", str(work), "mktree"],
                    input=f"100644 blob {blob}\t{fname}\n",
                    text=True,
                    capture_output=True,
                    check=True,
                )
                tree = t.stdout.strip()
                c = subprocess.run(
                    ["git", "-C", str(work), "commit-tree", tree, "-m", "raw"],
                    text=True,
                    capture_output=True,
                    check=True,
                )
                sha = c.stdout.strip()
                subprocess.run(
                    ["git", "-C", str(work), "push", "-f", "origin", f"{sha}:{ref}"],
                    check=True,
                    capture_output=True,
                )

            push_raw("refs/heads/wait/bad--toml", "continuation.toml", b"state = [broken\n")
            push_raw("refs/heads/wait/bad--missing", "other.txt", b"oops\n")
            push_raw(
                "refs/heads/wait/bad--utf8", "continuation.toml", b'state = "waiting"\n# \xff\n'
            )
            push_raw("refs/heads/wait/bad--empty", "continuation.toml", b"")
            push_raw(
                "refs/heads/wait/bad--types",
                "continuation.toml",
                (
                    b'key = "bad--types"\nclaim = "bad"\naction = "types"\n'
                    b'dep = "manual:x"\nstate = "waiting"\npriority = "high"\n'
                    b'waiter_session = "w1"\nwaiter_until = "never"\n'
                ),
            )

            rows = cont.view(store, clock=FakeClock())
            by_key = {r["key"]: r for r in rows}
            self.assertEqual(by_key["good--ci"]["class"], "waiting")
            for k in ("bad--toml", "bad--missing", "bad--utf8", "bad--empty"):
                self.assertEqual(by_key[k]["class"], "malformed", k)
            self.assertEqual(by_key["bad--types"]["class"], "waiting")
            self.assertEqual(by_key["bad--types"]["priority"], 3)

            # Strict get() on broken refs raises ContinuationError, not raw traceback
            for k in ("bad--toml", "bad--missing", "bad--utf8"):
                with self.assertRaises(cont.ContinuationError):
                    store.get(k)

            # CLI integration: --hours bounds, --manual resume, and ISO show output
            def run_cli(*args):
                orig_cls = cont.GitRefStore
                cont.GitRefStore = lambda repo=work, remote="origin": orig_cls(
                    repo=work, remote=remote
                )
                try:
                    import io
                    from contextlib import redirect_stderr, redirect_stdout

                    out, err = io.StringIO(), io.StringIO()
                    with redirect_stdout(out), redirect_stderr(err):
                        rc = cont.main(list(args))
                    return rc, out.getvalue(), err.getvalue()
                finally:
                    cont.GitRefStore = orig_cls

            rc_neg, _, err_neg = run_cli(
                "resume", "good--ci", "--session", "s1", "--by", "peer", "--hours", "-5", "--manual"
            )
            self.assertEqual(rc_neg, 2)
            self.assertIn("--hours", err_neg)

            rc_big, _, err_big = run_cli(
                "resume",
                "good--ci",
                "--session",
                "s1",
                "--by",
                "peer",
                "--hours",
                "9999",
                "--manual",
            )
            self.assertEqual(rc_big, 2)
            self.assertIn("--hours", err_big)

            rc_man, out_man, _ = run_cli(
                "resume", "good--ci", "--session", "s1", "--by", "peer", "--hours", "1", "--manual"
            )
            self.assertEqual(rc_man, 0)
            self.assertIn("--session s1 --disposition", out_man)

            rc_show, out_show, _ = run_cli("show", "good--ci")
            self.assertEqual(rc_show, 0)
            self.assertIn("# declared_at: ", out_show)
            self.assertIn("Z (", out_show)


class CooperativeLifecycle(unittest.TestCase):
    """bench/cooperative/LIFECYCLE.md section 1 and 5: investigation keys, receipts-first evidence."""

    ATT = "bench-x/20261203T170000Z-aaaaaaaaaaaa"
    NOW = __import__("datetime").datetime(
        2026, 12, 3, 18, 0, tzinfo=__import__("datetime").timezone.utc
    )

    def started(self, **kw):
        rec = {
            "recipe": "bench-x",
            "pin": SHA_A,
            "started_at": "2026-12-03T17:00:00Z",
            "cooperative": True,
            "registration": "c" * 64,
            "batches": 2,
            "batch_seconds": 300,
            "roles": {"candidate": SHA_A, "baseline": SHA_B},
        }
        rec.update(kw)
        return rec

    def batch(self, i, completeness="partial"):
        return {
            "index": i,
            "registration": "c" * 64,
            "completeness": completeness,
            "effort_seconds": 100,
            "active_started_at": "2026-12-03T17:00:00Z",
            "active_ended_at": "2026-12-03T17:50:00Z",
        }

    def probe(self, attempts, bundles=()):
        return cont.evidence_probe_from(lambda r: list(bundles), lambda: attempts, now=self.NOW)

    def test_investigation_keys_round_trip_and_old_keys_unchanged(self):
        key = cont.make_key("decoder-composition--pool", "readback")
        self.assertEqual(key, "decoder-composition--pool--readback")
        self.assertEqual(cont.split_key(key), ("decoder-composition--pool", "readback"))
        self.assertEqual(cont.split_key("synthesise--merge-55"), ("synthesise", "merge-55"))
        self.assertEqual(cont.card_id("decoder-composition--pool"), "decoder-composition")
        for claim, action in (("a--b--c", "x"), ("a", "b--c"), ("a---b", "x"), ("a", "")):
            with self.assertRaises(cont.ContinuationError):
                cont.make_key(claim, action)
        store = cont.MemoryStore()
        clock = FakeClock()
        k = cont.declare(
            store,
            "decoder-composition--pool",
            "readback",
            "hold-free:decoder-composition--pool",
            by="a",
            clock=clock,
        )
        self.assertEqual(store.get(k)[1]["claim"], "decoder-composition--pool")
        self.assertEqual(
            cont.parse_dep("hold-free:decoder-composition--pool")[1]["claim"],
            "decoder-composition--pool",
        )
        r = cont.resume(
            store, k, session="s", by="b", probe=lambda d: cont.Observation("ready"), clock=clock
        )
        self.assertIn("claim decoder-composition --investigation pool", r.detail)
        rows = cont.view(store, clock=clock, claims={"decoder-composition": {"needs_louis": "x"}})
        self.assertEqual(rows[0]["class"], "owner-blocked")  # the programme card is consulted
        self.assertEqual(cont.view(cont.MemoryStore(), clock=clock), [])

    def test_partial_progress_waits_never_ready(self):
        o = self.probe({self.ATT: {"started": self.started(), "batch-0000": self.batch(0)}})(
            ("evidence", {"recipe": "bench-x", "sha": SHA_A})
        )
        self.assertEqual(o.state, "waiting")
        self.assertIn("yielded", o.detail)

    def test_partial_archive_never_ready_by_fallback(self):
        bundles = [
            {"pin": SHA_A, "rel": "x/p.tar.gz", "commit": "e" * 40, "at": T0, "partial": True}
        ]
        o = self.probe({}, bundles)(("evidence", {"recipe": "bench-x", "sha": SHA_A}))
        self.assertEqual(o.state, "waiting")

    def test_final_ready_from_receipts_without_archives(self):
        ev = {
            "started": self.started(),
            "batch-0000": self.batch(0),
            "batch-0001": self.batch(1, "final"),
            "evidence": {
                "completeness": "final",
                "run": "bench-x/s-batch-0001",
                "evidence_commit": "f" * 40,
                "roles": {"candidate": SHA_A, "baseline": SHA_B},
                "published_at": "2026-12-03T17:55:00Z",
            },
        }

        def no_archives(recipe):
            raise AssertionError("archive discovery must not run for a receipted pin")

        o = cont.evidence_probe_from(no_archives, lambda: {self.ATT: ev}, now=self.NOW)(
            ("evidence", {"recipe": "bench-x", "sha": SHA_A})
        )
        self.assertEqual((o.state, o.value), ("ready", "f" * 40))
        self.assertIn("unread", o.detail)
        # the baseline SHA is not candidate evidence; with no receipt or bundle of its own it waits
        o = cont.evidence_probe_from(lambda r: [], lambda: {self.ATT: ev}, now=self.NOW)(
            ("evidence", {"recipe": "bench-x", "sha": SHA_B})
        )
        self.assertEqual(o.state, "waiting")

    def test_failed_attempt_terminates_the_wait(self):
        ev = {"started": self.started(cooperative=False, roles=None), "ended": {"exit": 1}}
        o = self.probe({self.ATT: ev})(("evidence", {"recipe": "bench-x", "sha": SHA_A}))
        self.assertEqual(o.state, "failed")
        self.assertIn("never rerun", o.detail)

    def test_unreadable_receipts_fall_back_then_unknown(self):
        def boom():
            raise OSError("no evidence ref")

        dep = ("evidence", {"recipe": "bench-x", "sha": SHA_A})
        self.assertEqual(cont.evidence_probe_from(lambda r: [], boom)(dep).state, "unknown")
        hit = [{"pin": SHA_A, "rel": "x/a.tar.gz", "commit": "e" * 40, "at": T0}]
        self.assertEqual(cont.evidence_probe_from(lambda r: hit, boom)(dep).state, "ready")


# continuation-watch-disposition-fence (incident 2026-12-12T202901Z-5eed7f). Frozen before editing
# continuation.py: a watcher is a reporter, never an owner. An observation it returns after an
# interleaved `resume` (and `done`) must not change state, acquisition or disposition.
class TestWatchDispositionFence(unittest.TestCase):
    KEY = "c--gate"

    def setUp(self):
        self.store = cont.MemoryStore()
        self.clock = FakeClock()
        cont.declare(self.store, "c", "gate", f"pr:9@{SHA_A}", by="a", clock=self.clock)

    def ready_probe(self, dep):
        return obs("ready", at=T0)

    def interleaved(self, final, *, then_done):
        """A watch whose probe sees `resume` (and optionally `done`) land before it returns."""

        def probe(dep):
            r = cont.resume(
                self.store, self.KEY, session="R", by="r", probe=self.ready_probe, clock=self.clock
            )
            self.assertEqual(r.outcome, "acquired")
            if then_done:
                cont.done(
                    self.store, self.KEY, session="R", disposition="read it", clock=self.clock
                )
            return obs(final, at=T0, detail=f"{final} seen")

        return cont.watch(
            self.store, self.KEY, session="W", holder="w", probe=probe, clock=self.clock, timeout=60
        )

    def assert_waiter_released(self, rec):
        for k in ("waiter_session", "waiter_holder", "waiter_until"):
            self.assertNotIn(k, rec)

    # (1) and (3): the resumer keeps its acquisition, and its done succeeds
    def test_interleaved_acquisition_survives_every_observation(self):
        for final in ("ready", "failed", "superseded"):
            with self.subTest(final=final):
                self.setUp()
                r = self.interleaved(final, then_done=False)
                self.assertFalse(r.ok)
                rec = self.store.get(self.KEY)[1]
                self.assertEqual(rec["state"], "acquired")
                self.assertEqual(rec["acquired_session"], "R")
                self.assertNotIn("ended_observed", rec)
                self.assert_waiter_released(rec)
                done = cont.done(
                    self.store, self.KEY, session="R", disposition="judged", clock=self.clock
                )
                self.assertEqual(done["state"], "done")

    # (2) and (3): a done disposition stays done, and a second resume refuses
    def test_interleaved_done_stays_done(self):
        for final in ("ready", "failed", "superseded"):
            with self.subTest(final=final):
                self.setUp()
                r = self.interleaved(final, then_done=True)
                self.assertFalse(r.ok)
                rec = self.store.get(self.KEY)[1]
                self.assertEqual(rec["state"], "done")
                self.assertEqual(rec["disposition"], "read it")
                self.assertIn("disposed_at", rec)
                self.assert_waiter_released(rec)
                again = cont.resume(
                    self.store,
                    self.KEY,
                    session="S",
                    by="s",
                    probe=self.ready_probe,
                    clock=self.clock,
                )
                self.assertFalse(again.ok)
                self.assertEqual(self.store.get(self.KEY)[1]["state"], "done")

    # (4) without an interleaved acquisition, outcomes and records are byte-identical to 4313d248
    BASE = {
        "key": "c--gate",
        "claim": "c",
        "action": "gate",
        "dep": f"pr:9@{SHA_A}",
        "next": "",
        "critical": False,
        "priority": 3,
        "by": "a",
        "independent": False,
        "declared_at": T0,
    }
    EXPECTED = {
        "ready": (
            ("ready", "ready seen", 8),
            {
                "state": "ready",
                "last_detail": "ready seen",
                "ready_observed": T0 + 1193,
                "ready_authoritative": T0 + 900,
            },
        ),
        "failed": (
            ("failed", "failed seen", 8),
            {"state": "failed", "last_detail": "failed seen", "ended_observed": T0 + 1193},
        ),
        "superseded": (
            ("superseded", "superseded seen", 8),
            {"state": "superseded", "last_detail": "superseded seen", "ended_observed": T0 + 1193},
        ),
        None: (
            ("timeout", "still waiting after 3600s; pin and next action kept", 17),
            {"state": "waiting"},
        ),
    }

    def plain(self, final, start):
        steps = (
            []
            if final is None
            else [(start + 900, obs(final, at=start + 900, detail=f"{final} seen"))]
        )
        r = cont.watch(
            self.store,
            self.KEY,
            session="W",
            holder="w",
            probe=Script(self.clock, steps),
            clock=self.clock,
            timeout=3600,
        )
        return (r.outcome, r.detail, r.polls), self.store.get(self.KEY)[1]

    def test_uninterleaved_watch_unchanged(self):
        for final, (result, fields) in self.EXPECTED.items():
            with self.subTest(final=final):
                self.setUp()
                got = self.plain(final, T0)
                self.assertEqual(got, (result, {**self.BASE, **fields}))

    def test_acquisition_expired_before_the_watch_unchanged(self):
        cont.resume(
            self.store,
            self.KEY,
            session="old",
            by="old",
            probe=self.ready_probe,
            clock=self.clock,
            ttl=60,
        )
        self.clock.t += 61
        got = self.plain("ready", self.clock.t)
        self.assertEqual(
            got,
            (
                ("ready", "ready seen", 8),
                {
                    **self.BASE,
                    "state": "ready",
                    "last_detail": "ready seen",
                    "ready_observed": T0,
                    "ready_authoritative": T0,
                    "first_acquired_at": T0,
                    "acquired_at": T0,
                    "acquired_by": "old",
                    "acquired_session": "old",
                    "acquired_until": T0 + 60,
                },
            ),
        )


# Added with the fence (beyond the frozen clauses above): records a pre-fence watcher already
# reopened (state ready/failed/superseded but carrying `disposed_at`, which only `done` writes)
# read as done, so they are neither advertised nor acquirable for a second execution.
class TestReopenedDisposition(unittest.TestCase):
    def test_reopened_record_reads_done(self):
        store = cont.MemoryStore()
        clock = FakeClock()
        cont.declare(store, "c", "gate", f"pr:9@{SHA_A}", by="a", clock=clock)
        tok, rec = store.get("c--gate")
        rec.update(
            state="ready",
            disposition="read it",
            disposed_at=T0,
            acquired_session="R",
            acquired_by="r",
            acquired_at=T0,
            acquired_until=T0 + 1800,
        )
        self.assertTrue(store.cas("c--gate", tok, rec)[0])
        clock.t += 3600
        ready = Script(clock, [(T0, obs("ready", at=T0))])
        r = cont.resume(store, "c--gate", session="S", by="s", probe=ready, clock=clock)
        self.assertEqual((r.outcome, r.ok), ("done", False))
        w = cont.watch(store, "c--gate", session="W", holder="w", probe=ready, clock=clock)
        self.assertEqual((w.outcome, w.polls), ("done", 0))
        self.assertEqual(cont.view(store, clock=clock), [])
        rows = cont.view(store, clock=clock, include_done=True)
        self.assertEqual([row["class"] for row in rows], ["done"])
        self.assertEqual(store.get("c--gate")[1]["state"], "ready")  # read-only: nothing rewritten


if __name__ == "__main__":
    unittest.main()
