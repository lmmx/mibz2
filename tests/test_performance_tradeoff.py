"""Performance trade-off pressure: frozen fixtures for both evidence classes.

The original contract (`tradeoff`, #1819) and the 2 December extension (`escalation`,
#2274) replay authenticated archived data from tests/fixtures/performance_tradeoff;
no benchmark is rerun. Negative fixtures vary one material fact at a time.
"""
import copy
import dataclasses
import json
import pathlib
import shutil
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "frontier" / "tools"))
import performance_tradeoff as pt

FIX = pathlib.Path(__file__).resolve().parent / "fixtures" / "performance_tradeoff"
C1819 = "0e422376d2abf3317c20c05d1ec106402bc8cdf5"
C2274 = "6ec25f3602074614a29b32860a769dfc2c769333"
OTHER = "f" * 40


def loaded():
    return {ev.source: (ev, ctx) for ev, ctx in pt.load_manifest(FIX)}


def cell(corpus, threads, metric, p, lo, hi, control=False):
    return pt.Cell(corpus, threads, metric, p, lo, hi, control)


def local(**kw):
    """A synthetic local diagnostic shaped like #2274 (value, blind control, secondary veto)."""
    base = dict(
        source="synthetic", instrument="local", verdict="FAIL", candidate="a" * 40, base="b" * 40,
        verified=True, parity=(63, 63), errors_ok=True, controls_declared=True,
        cells=(cell("wikidata", 3, "rss", 0.49, 0.47, 0.50),
               cell("wikidata", 3, "wall", 0.84, 0.70, 1.01),
               cell("wikidata", 1, "wall", 1.14, 0.79, 1.64, True),
               cell("wikidata", 1, "cpu", 1.15, 0.80, 1.64, True),
               cell("random", 2, "wall", 1.03, 0.73, 1.47),
               cell("random", 2, "cpu", 1.06, 0.79, 1.43)),
        failed=(pt.Gate("random", 2, "secondary-timing"),))
    base.update(kw)
    return pt.Evidence(**base)


def target(**kw):
    """A synthetic target STOP shaped like #1819."""
    base = dict(
        source="synthetic", instrument="target", verdict="STOP", candidate=C1819, base="b" * 40,
        verified=True, parity=(36, 36), errors_ok=True,
        cells=(cell("text", 1, "rss", 0.84, 0.83, 0.84), cell("text", 1, "wall", 1.01, 0.99, 1.03),
               cell("pattern", 1, "wall", 1.1225, 1.084, 1.162), cell("records", 1, "wall", 1.0, 0.99, 1.01)),
        failed=(pt.Gate("pattern", 1, "secondary-timing"),))
    base.update(kw)
    return pt.Evidence(**base)


def ctx_for(ev, **kw):
    """An observed, current, otherwise empty shared state for a synthetic evidence item."""
    base = dict(current={"candidate": ev.candidate, "base": ev.base}, queue={}, target_verdicts={})
    base.update(kw)
    return pt.Context(**base)


def cl(ev, **kw):
    return pt.classify(ev, ctx_for(ev, **kw))


AUTH = [{"candidate": C1819, "max_ratio": 1.1225, "cells": ["pattern/1"], "ref": "§2a"}]


class FixtureIntegrity(unittest.TestCase):
    def test_tampered_identity_differs_and_missing_files_fail_closed(self):
        with tempfile.TemporaryDirectory() as d:
            root = pathlib.Path(d) / "fx"
            shutil.copytree(FIX, root)
            (root / "1819" / "outcome.txt").write_text("PASS\n")
            m = json.loads((root / "manifest.json").read_text())
            del m["items"][1]["files"]
            (root / "manifest.json").write_text(json.dumps(m))
            got = {ev.source: ev for ev, _ in pt.load_manifest(root)}
        self.assertNotEqual(got["#1819"].identity, loaded()["#1819"][0].identity)
        self.assertIs(got["#2274"].verified, None)

    def test_unpinned_base_is_unknown(self):
        with tempfile.TemporaryDirectory() as d:
            root = pathlib.Path(d) / "fx"
            shutil.copytree(FIX, root)
            m = json.loads((root / "manifest.json").read_text())
            del m["items"][1]["base_blobs"]
            (root / "manifest.json").write_text(json.dumps(m))
            got = {ev.source: pt.classify(ev, c) for ev, c in pt.load_manifest(root)}
        self.assertEqual(got["#2274"].status, "unknown")

    def test_pins_and_digests_verify(self):
        items = loaded()
        self.assertEqual(set(items), {"#1819", "#2274"})
        for ev, _ in items.values():
            self.assertTrue(ev.verified, ev.source)

    def test_tampered_file_fails_closed(self):
        with tempfile.TemporaryDirectory() as d:
            root = pathlib.Path(d) / "fx"
            shutil.copytree(FIX, root)
            s = root / "2274" / "summary.json"
            s.write_text(s.read_text().replace('"local_criteria_met": false', '"local_criteria_met": true'))
            got = {ev.source: pt.classify(ev, ctx) for ev, ctx in pt.load_manifest(root)}
        self.assertEqual(got["#2274"].status, "unknown")
        self.assertEqual(got["#1819"].status, "suppressed")  # untouched item unaffected

    def test_mismatched_pin_fails_closed(self):
        with tempfile.TemporaryDirectory() as d:
            root = pathlib.Path(d) / "fx"
            shutil.copytree(FIX, root)
            m = json.loads((root / "manifest.json").read_text())
            m["items"][1]["candidate"] = OTHER
            (root / "manifest.json").write_text(json.dumps(m))
            got = {ev.source: pt.classify(ev, ctx) for ev, ctx in pt.load_manifest(root)}
        self.assertEqual(got["#2274"].status, "unknown")
        self.assertIn("pins", got["#2274"].reasons[0])


class Escalation2274(unittest.TestCase):
    def setUp(self):
        self.ev, self.ctx = loaded()["#2274"]

    def test_replayed_measurements(self):
        ev = self.ev
        self.assertEqual((ev.verdict, ev.instrument, ev.parity), ("FAIL", "local", (63, 63)))
        cells = {(c.corpus, c.threads, c.metric): c for c in ev.cells}
        self.assertEqual(len({(c.corpus, c.threads) for c in ev.cells}), 21)  # 7 corpora x 3
        w1 = cells[("wikidata", 1, "cpu")]
        self.assertTrue(w1.control)
        self.assertEqual((round(w1.point, 4), round(w1.lo, 4), round(w1.hi, 4)), (1.15, 0.8044, 1.6442))
        self.assertLess(cells[("wikidata", 3, "rss")].point, 0.50)
        summary = pt.load_json(FIX / "2274" / "summary.json")
        w3 = [r for r in summary["results"] if (r["corpus"], r["threads"], r["arm"]) == ("wikidata", 3, "candidate")]
        self.assertEqual(round(w3[0]["rss_median_ratio"], 4), 0.4897)
        p3 = cells[("pattern", 3, "cpu")]
        self.assertTrue(p3.harm and not p3.control)

    def test_opportunity_and_real_blocker(self):
        d = pt.classify(self.ev, self.ctx)
        self.assertEqual((d.evidence_class, d.route), ("escalation", "target-recipe"))
        self.assertEqual(d.status, "suppressed")  # existing continuation's paths are held
        self.assertIn("low-thread-open-unification", d.action)
        self.assertIn("held by segmented-scratch-decoupled-flush-rescue", d.action)
        text = " ".join(d.reasons)
        self.assertIn("wikidata/1 cpu 1.1500 [0.8044, 1.6442]", text)
        self.assertIn("reuse it, no new claim", text)
        self.assertIn("draft PR: assessable, not merge- or dispatch-ready", text)
        self.assertTrue(any("pattern/3 cpu" in r and "not noise" in r for r in d.risks))
        self.assertTrue(any("machine code" in r for r in d.risks))

    def test_unblocked_continuation_is_attracted_not_duplicated(self):
        ctx = dataclasses.replace(self.ctx, conflicts={})
        d = pt.classify(self.ev, ctx)
        self.assertEqual(d.status, "signal")
        self.assertEqual(d.action, "`frontier.py claim low-thread-open-unification --by AGENT`")

    def test_full_route_stop_does_not_transfer(self):
        # The earlier valid target STOP is for d7335292, not this candidate.
        self.assertNotIn(C2274, self.ctx.target_verdicts)
        ctx = dataclasses.replace(self.ctx, target_verdicts={C2274: "STOP"})
        d = pt.classify(self.ev, ctx)
        self.assertEqual(d.status, "none")
        self.assertIn("already stands", d.reasons[0])

    def test_queued_or_held_successor_is_not_new_demand(self):
        for state in ("prepared", "queued", "running"):
            d = pt.classify(self.ev, dataclasses.replace(self.ctx, queue={C2274: state}))
            self.assertEqual(d.status, "suppressed")
            self.assertIn("not another preparation demand", d.reasons[-1])
        held = [{"claim": "low-thread-open-unification", "status": "open", "holder": "codex"}]
        d = pt.classify(self.ev, dataclasses.replace(self.ctx, successors=held, conflicts={}))
        self.assertEqual(d.status, "suppressed")
        self.assertIn("do not duplicate", d.action)

    def test_unavailable_ledger_is_unknown(self):
        d = pt.classify(self.ev, dataclasses.replace(self.ctx, queue=None))
        self.assertEqual(d.status, "unknown")
        self.assertIn("ledger unavailable", d.reasons[-1])

    def test_stale_candidate_is_unknown(self):
        ctx = dataclasses.replace(self.ctx, current={"candidate": OTHER, "base": self.ev.base})
        self.assertEqual(pt.classify(self.ev, ctx).status, "unknown")

    def test_disposition_relieves_until_material_change(self):
        ctx = dataclasses.replace(self.ctx, dispositions={self.ev.identity: "recipe prepared"})
        self.assertEqual(pt.classify(self.ev, ctx).status, "relieved")
        moved = dataclasses.replace(self.ev, base="c" * 40)
        self.assertNotEqual(moved.identity, self.ev.identity)
        ctx2 = dataclasses.replace(ctx, current={"candidate": C2274, "base": "c" * 40})
        self.assertNotEqual(pt.classify(moved, ctx2).status, "relieved")
        policy = dataclasses.replace(self.ev, policy="revised")
        self.assertNotEqual(pt.classify(policy, ctx).status, "relieved")


class EscalationNegatives(unittest.TestCase):
    def test_synthetic_positive(self):
        d = cl(local())
        self.assertEqual((d.status, d.route), ("signal", "target-recipe"))

    def test_reliable_negative_timing_with_stable_controls(self):
        stable = (cell("wikidata", 3, "rss", 0.49, 0.47, 0.50),
                  cell("wikidata", 1, "wall", 1.00, 0.99, 1.01, True),
                  cell("wikidata", 1, "cpu", 1.00, 0.99, 1.01, True),
                  cell("random", 2, "wall", 1.12, 1.08, 1.16), cell("random", 2, "cpu", 1.12, 1.08, 1.16))
        d = cl(local(cells=stable))
        self.assertEqual(d.status, "none")
        self.assertIn("controls discriminate", d.reasons[0])

    def test_no_material_value(self):
        cells = tuple(c if c.metric != "rss" else dataclasses.replace(c, point=0.97, lo=0.95, hi=0.99)
                      for c in local().cells)
        self.assertEqual(cl(local(cells=cells)).status, "none")

    def test_genuine_primary_loss(self):
        cells = local().cells + (cell("text", 2, "wall", 1.08, 1.03, 1.13),)
        d = cl(local(cells=cells))
        self.assertEqual(d.status, "none")
        self.assertIn("primary loss", d.reasons[0])

    def test_parity_safety_memory_failures_decide(self):
        for kw in ({"parity": (62, 63)}, {"errors_ok": False}, {"safety_ok": False},
                   {"cells": local().cells + (cell("records", 2, "rss", 1.15, 1.12, 1.18),)},
                   {"failed": (pt.Gate("text", 1, "memory"),)}):
            d = cl(local(**kw))
            self.assertEqual(d.status, "none", kw)
            self.assertIn("hard failure", d.reasons[0])

    def test_missing_evidence_is_unknown(self):
        for kw in ({"candidate": None}, {"parity": None}, {"verified": None}, {"cells": ()},
                   {"verdict": "INCOMPLETE"}):
            self.assertEqual(cl(local(**kw)).status, "unknown", kw)

    def test_missing_control_is_unknown_not_noise(self):
        no_ctl = tuple(dataclasses.replace(c, control=False) for c in local().cells)
        for ev in (local(controls_declared=False), local(cells=no_ctl)):
            d = cl(ev)
            self.assertEqual(d.status, "unknown")
            self.assertIn("not proof of noise", d.reasons[0])

    def test_matched_metric(self):
        wall_only = tuple(c for c in local().cells if not (c.control and c.metric == "cpu"))
        d = cl(local(cells=wall_only))
        self.assertEqual(d.status, "unknown")
        self.assertIn("metric(s) cpu", d.reasons[0])

    def test_conflicting_ownership_and_flags(self):
        succ = [{"claim": "x", "status": "open", "holder": None}]
        d = cl(local(), successors=succ, conflicts={"x": "y"})
        self.assertEqual(d.status, "suppressed")
        self.assertIn("paths held by y", d.action)
        d = cl(local(), successors=succ, flags=frozenset({"x"}))
        self.assertIn("open flag", d.action)

    def test_repeated_identical_evidence_counts_once(self):
        ev = local()
        self.assertEqual(len(pt.project([(ev, ctx_for(ev)), (copy.copy(ev), ctx_for(ev))])), 1)
        moved = local(base="c" * 40)
        self.assertEqual(len(pt.project([(ev, ctx_for(ev)), (moved, ctx_for(moved))])), 2)
        other_cells = local(cells=local().cells[:-1] + (cell("random", 2, "cpu", 1.2, 0.9, 1.5),))
        self.assertNotEqual(other_cells.identity, ev.identity)

    def test_unobserved_state_fails_closed(self):
        ev = local()
        self.assertEqual(pt.classify(ev).status, "unknown")  # no current pins observed
        for kw in ({"queue": None}, {"target_verdicts": None}):
            self.assertEqual(cl(ev, **kw).status, "unknown", kw)

    def test_empty_parity_is_unknown_not_failure(self):
        d = cl(local(parity=(0, 0)))
        self.assertEqual(d.status, "unknown")

    def test_fail_without_timing_veto_is_unknown(self):
        self.assertEqual(cl(local(failed=())).status, "unknown")
        calm = tuple(c for c in local().cells if c.corpus != "random")
        self.assertEqual(cl(local(cells=calm)).status, "unknown")

    def test_unknown_safety_is_a_risk_not_a_pass(self):
        d = cl(local())
        self.assertTrue(any("safety not evidenced" in r for r in d.risks))

    def test_prior_disposition_never_relieves_invalid_evidence(self):
        ev = local(verified=False)
        self.assertEqual(cl(ev, dispositions={ev.identity: "x"}).status, "unknown")
        self.assertEqual(cl(local(verdict="VOID"), dispositions={local(verdict="VOID").identity: "x"}).status,
                         "none")

    def test_paired_parity_requires_hashes(self):
        rows = [{"corpus": "text", "threads": 1, "sha256": None, "err_kind": None}] * 2
        ev = pt.from_paired_summary({"results": [], "local_criteria_met": False}, rows, source="s",
                                    arm="candidate", candidate="a" * 40, base="b" * 40,
                                    controls=None, verified=True)
        self.assertEqual(ev.parity, (0, 2))

    def test_local_pass_or_void_creates_nothing(self):
        self.assertEqual(cl(local(verdict="PASS")).status, "none")
        self.assertEqual(cl(local(verdict="VOID")).status, "none")


class GateParsing(unittest.TestCase):
    def test_explicit_kinds(self):
        k = pt._gate_kind
        self.assertEqual(k("no primary wall loss"), "primary-timing")
        self.assertEqual(k("secondary wall <= 1.050"), "secondary-timing")
        self.assertEqual(k("rss <= 1.100"), "memory")
        self.assertEqual(k("or text/8 rss interval below 0.900"), "gain")
        self.assertEqual(k("primary wall gain >= 2x loss"), "other")

    def test_failed_gain_gate_is_not_a_hard_failure(self):
        ev = target(failed=(pt.Gate("text", 1, "gain"), pt.Gate("pattern", 1, "secondary-timing")))
        self.assertEqual(cl(ev, authorisations=AUTH).status, "signal")

    def test_secondary_kind_on_primary_corpus_fails_closed(self):
        # A "secondary" timing gate on a primary corpus is not a secondary veto.
        summary = {"verdict": "STOP", "gates": {"text/1 secondary wall <= 1.050": False},
                   "cells": {"text/1": {"wall_ratio_ci": [1.06, 0.99, 1.13], "rss_ratio_ci": [0.8, 0.79, 0.81]}}}
        ev = pt.from_gate_summary(summary, source="s", candidate=C1819, base="b" * 40,
                                  parity=(1, 1), verified=True)
        self.assertEqual([g.kind for g in ev.failed], ["other"])
        self.assertEqual(cl(ev).status, "unknown")


class ReviewFindings(unittest.TestCase):
    """Independent review of gate semantics (2 December): each case was fail-open before."""

    def test_failed_gain_gate_cells_never_become_the_secondary_veto(self):
        # text/1 wall 1.09 spans parity (not primary harm); its failed gain gate must not make
        # it part of the "isolated secondary veto" or raise the worst ratio past 1.10.
        cells = target().cells[:1] + (cell("text", 1, "wall", 1.09, 0.98, 1.20),
                                      cell("text", 8, "rss", 0.85, 0.84, 0.86),
                                      cell("pattern", 1, "wall", 1.08, 1.03, 1.13))
        ev = target(cells=cells, failed=(pt.Gate("text", 1, "gain"), pt.Gate("pattern", 1, "secondary-timing")))
        d = cl(ev)
        self.assertEqual((d.status, d.route), ("signal", "tradeoff-assessment"))
        veto = [r for r in d.reasons if r.startswith("isolated secondary veto")]
        self.assertEqual(veto, ["isolated secondary veto: pattern/1 wall 1.0800 [1.0300, 1.1300]"])

    def test_primary_control_with_established_harm_is_not_excluded(self):
        # Declaring a primary cell an unchanged-route control does not make its established
        # slowdown noise: it is either instrument bias or genuine primary harm.
        cells = local().cells + (cell("text", 1, "wall", 1.12, 1.04, 1.21, True),)
        d = cl(local(cells=cells))
        self.assertEqual(d.status, "unknown")
        self.assertTrue(any("text/1 wall" in r for r in d.reasons))
        # A spanning primary control remains the non-discriminating instrument evidence.
        self.assertEqual(cl(local()).status, "signal")

    def test_local_secondary_loss_on_primary_corpus_is_unknown(self):
        ev = local(failed=(pt.Gate("random", 2, "secondary-timing"), pt.Gate("text", 2, "other")))
        self.assertEqual(cl(ev).status, "unknown")
        summary = {"local_criteria_met": False, "results": [],
                   "secondary_losses": [{"arm": "c", "corpus": "text", "threads": 2}]}
        ev = pt.from_paired_summary(summary, [], source="s", arm="c", candidate="a" * 40,
                                    base="b" * 40, controls=None, verified=True)
        self.assertEqual([g.kind for g in ev.failed], ["other"])


class Tradeoff1819(unittest.TestCase):
    def setUp(self):
        self.ev, self.ctx = loaded()["#1819"]

    def test_replayed_stop(self):
        ev = self.ev
        self.assertEqual((ev.verdict, ev.parity), ("STOP", (36, 36)))
        self.assertEqual([(g.corpus, g.threads, g.kind) for g in ev.failed], [("pattern", 1, "secondary-timing")])
        p1 = [c for c in ev.cells if (c.corpus, c.threads, c.metric) == ("pattern", 1, "wall")][0]
        self.assertEqual(round(p1.point, 4), 1.1225)

    def test_projection_exposes_successor_blocker(self):
        d = pt.classify(self.ev, self.ctx)
        self.assertEqual((d.evidence_class, d.route, d.status), ("tradeoff", "production-admission", "suppressed"))
        self.assertIn("segmented-scratch-rss-trim-rescue paths held by segmented-scratch-decoupled-flush-rescue",
                      d.action)
        self.assertTrue(any("text/1 rss 0.8375" in r for r in d.reasons))

    def test_free_successor_is_the_remedy(self):
        d = pt.classify(self.ev, dataclasses.replace(self.ctx, conflicts={}))
        self.assertEqual(d.action, "`frontier.py claim segmented-scratch-rss-trim-rescue --by AGENT`")

    def test_authorisation_does_not_transfer(self):
        other = dataclasses.replace(self.ev, candidate=OTHER)
        ctx = dataclasses.replace(self.ctx, current={"candidate": OTHER, "base": self.ev.base})
        d = pt.classify(other, ctx)
        self.assertEqual((d.route, d.status), ("needs_louis", "signal"))
        self.assertIn("needs_louis", d.action)  # exposed once, not replaced by the successor claim
        self.assertIn("segmented-scratch-rss-trim-rescue", " ".join(d.reasons))

    def test_verdict_is_not_mutated(self):
        before = json.dumps(dataclasses.asdict(self.ev), sort_keys=True)
        pt.classify(self.ev, self.ctx)
        self.assertEqual(before, json.dumps(dataclasses.asdict(self.ev), sort_keys=True))
        self.assertEqual((FIX / "1819" / "outcome.txt").read_text().strip(), "STOP")


class TradeoffNegatives(unittest.TestCase):
    def test_owner_reserved_without_authorisation(self):
        self.assertEqual(cl(target()).route, "needs_louis")
        self.assertEqual(cl(target(), authorisations=AUTH).route, "production-admission")

    def test_within_delegated_limit_is_assessment(self):
        cells = tuple(dataclasses.replace(c, point=1.07, lo=1.04, hi=1.10) if c.corpus == "pattern" else c
                      for c in target().cells)
        self.assertEqual(cl(target(cells=cells)).route, "tradeoff-assessment")

    def test_hard_failure_with_many_passes(self):
        passes = tuple(cell(c, t, m, 1.0, 0.99, 1.01) for c in ("records", "random", "runs", "onebyte")
                       for t in (1, 4, 8, 10) for m in ("wall", "rss"))
        d = cl(target(parity=(35, 36), cells=target().cells + passes))
        self.assertEqual(d.status, "none")
        self.assertIn("parity 35/36", d.reasons[0])

    def test_primary_harm_no_gain_widespread_void_unknown_stale(self):
        harm = target(failed=(pt.Gate("text", 4, "primary-timing"),))
        self.assertEqual(cl(harm).status, "none")
        nogain = target(cells=tuple(c for c in target().cells if c.metric != "rss"))
        self.assertIn("no material", cl(nogain).reasons[0])
        wide = target(failed=(pt.Gate("pattern", 1, "secondary-timing"), pt.Gate("runs", 1, "secondary-timing")))
        self.assertIn("widespread", cl(wide).reasons[0])
        self.assertEqual(cl(target(verdict="VOID")).status, "none")
        self.assertEqual(cl(target(verdict="INCOMPLETE")).status, "unknown")
        self.assertEqual(cl(target(verified=False)).status, "unknown")
        self.assertEqual(cl(target(failed=(pt.Gate("?", 0, "other"),))).status, "unknown")

    def test_pass_count_never_signals(self):
        many = target(verdict="PASS", failed=())
        self.assertEqual(cl(many).status, "none")

    def test_prospective_policy_change_reopens(self):
        ev = target()
        ctx = ctx_for(ev, dispositions={ev.identity: "deferred"})
        self.assertEqual(pt.classify(ev, ctx).status, "relieved")
        self.assertEqual(pt.classify(dataclasses.replace(ev, policy="v2"), ctx).status, "signal")

    def test_brief_lines(self):
        lines = pt.format_lines(pt.project(pt.load_manifest(FIX)))
        self.assertTrue(lines[1].startswith("## Performance trade-off pressure"))
        self.assertTrue(any(line.startswith("- SUPPRESSED escalation #2274") for line in lines))
        self.assertEqual(pt.format_lines([cl(target(verdict="PASS", failed=()))])[-1],
                         "- nothing sensed")


if __name__ == "__main__":
    unittest.main()
