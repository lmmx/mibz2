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


_LOADED = []


def loaded():
    """The pinned fixtures, loaded once (the #2313 bootstrap is slow); contexts are fresh copies."""
    if not _LOADED:
        _LOADED.append({ev.source: (ev, ctx) for ev, ctx in pt.load_manifest(FIX)})
    return {k: (ev, copy.deepcopy(ctx)) for k, (ev, ctx) in _LOADED[0].items()}


def cell(corpus, threads, metric, p, lo, hi, control=False):
    return pt.Cell(corpus, threads, metric, p, lo, hi, control)


def local(**kw):
    """A synthetic local diagnostic shaped like #2274 (value, blind control, secondary veto)."""
    base = dict(
        source="synthetic",
        instrument="local",
        verdict="FAIL",
        candidate="a" * 40,
        base="b" * 40,
        verified=True,
        parity=(63, 63),
        errors_ok=True,
        controls_declared=True,
        cells=(
            cell("wikidata", 3, "rss", 0.49, 0.47, 0.50),
            cell("wikidata", 3, "wall", 0.84, 0.70, 1.01),
            cell("wikidata", 1, "wall", 1.14, 0.79, 1.64, True),
            cell("wikidata", 1, "cpu", 1.15, 0.80, 1.64, True),
            cell("random", 2, "wall", 1.03, 0.73, 1.47),
            cell("random", 2, "cpu", 1.06, 0.79, 1.43),
        ),
        failed=(pt.Gate("random", 2, "secondary-timing"),),
    )
    base.update(kw)
    return pt.Evidence(**base)


def target(**kw):
    """A synthetic target STOP shaped like #1819."""
    base = dict(
        source="synthetic",
        instrument="target",
        verdict="STOP",
        candidate=C1819,
        base="b" * 40,
        verified=True,
        parity=(36, 36),
        errors_ok=True,
        cells=(
            cell("text", 1, "rss", 0.84, 0.83, 0.84),
            cell("text", 1, "wall", 1.01, 0.99, 1.03),
            cell("pattern", 1, "wall", 1.1225, 1.084, 1.162),
            cell("records", 1, "wall", 1.0, 0.99, 1.01),
        ),
        failed=(pt.Gate("pattern", 1, "secondary-timing"),),
    )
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
        self.assertEqual(set(items), {"#1819", "#2274", "#1795", "#2313", "#3255 r1"})
        for ev, _ in items.values():
            if ev.source == "#2313":  # digests verify; no structured commit identity exists
                self.assertIsNone(ev.verified)
                continue
            self.assertTrue(ev.verified, ev.source)

    def test_tampered_file_fails_closed(self):
        with tempfile.TemporaryDirectory() as d:
            root = pathlib.Path(d) / "fx"
            shutil.copytree(FIX, root)
            s = root / "2274" / "summary.json"
            s.write_text(
                s.read_text().replace('"local_criteria_met": false', '"local_criteria_met": true')
            )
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
        self.assertEqual(
            (round(w1.point, 4), round(w1.lo, 4), round(w1.hi, 4)), (1.15, 0.8044, 1.6442)
        )
        self.assertLess(cells[("wikidata", 3, "rss")].point, 0.50)
        summary = pt.load_json(FIX / "2274" / "summary.json")
        w3 = [
            r
            for r in summary["results"]
            if (r["corpus"], r["threads"], r["arm"]) == ("wikidata", 3, "candidate")
        ]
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
        stable = (
            cell("wikidata", 3, "rss", 0.49, 0.47, 0.50),
            cell("wikidata", 1, "wall", 1.00, 0.99, 1.01, True),
            cell("wikidata", 1, "cpu", 1.00, 0.99, 1.01, True),
            cell("random", 2, "wall", 1.12, 1.08, 1.16),
            cell("random", 2, "cpu", 1.12, 1.08, 1.16),
        )
        d = cl(local(cells=stable))
        self.assertEqual(d.status, "none")
        self.assertIn("controls discriminate", d.reasons[0])

    def test_no_material_value(self):
        cells = tuple(
            c if c.metric != "rss" else dataclasses.replace(c, point=0.97, lo=0.95, hi=0.99)
            for c in local().cells
        )
        self.assertEqual(cl(local(cells=cells)).status, "none")

    def test_genuine_primary_loss(self):
        cells = local().cells + (cell("text", 2, "wall", 1.08, 1.03, 1.13),)
        d = cl(local(cells=cells))
        self.assertEqual(d.status, "none")
        self.assertIn("primary loss", d.reasons[0])

    def test_parity_safety_memory_failures_decide(self):
        for kw in (
            {"parity": (62, 63)},
            {"errors_ok": False},
            {"safety_ok": False},
            {"allocation": "unbounded"},
            {"failed": (pt.Gate("text", 1, "memory"),)},
        ):
            d = cl(local(**kw))
            self.assertEqual(d.status, "none", kw)
            self.assertIn("hard failure", d.reasons[0])

    def test_bounded_memory_growth_is_weighed_not_a_veto(self):
        """§2 rule 4 (14 December 2026): growth beyond 10% is reported, never a hard failure."""
        d = cl(local(cells=local().cells + (cell("records", 2, "rss", 1.15, 1.12, 1.18),)))
        self.assertNotEqual(d.status, "none")
        self.assertTrue(any("§2 rule 4 report: peak RSS +15.0% at records/2" in r for r in d.risks))

    def test_missing_evidence_is_unknown(self):
        for kw in (
            {"candidate": None},
            {"parity": None},
            {"verified": None},
            {"cells": ()},
            {"verdict": "INCOMPLETE"},
        ):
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
        self.assertEqual(
            cl(local(verdict="VOID"), dispositions={local(verdict="VOID").identity: "x"}).status,
            "none",
        )

    def test_paired_parity_requires_hashes(self):
        rows = [{"corpus": "text", "threads": 1, "sha256": None, "err_kind": None}] * 2
        ev = pt.from_paired_summary(
            {"results": [], "local_criteria_met": False},
            rows,
            source="s",
            arm="candidate",
            candidate="a" * 40,
            base="b" * 40,
            controls=None,
            verified=True,
        )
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
        summary = {
            "verdict": "STOP",
            "gates": {"text/1 secondary wall <= 1.050": False},
            "cells": {
                "text/1": {"wall_ratio_ci": [1.06, 0.99, 1.13], "rss_ratio_ci": [0.8, 0.79, 0.81]}
            },
        }
        ev = pt.from_gate_summary(
            summary, source="s", candidate=C1819, base="b" * 40, parity=(1, 1), verified=True
        )
        self.assertEqual([g.kind for g in ev.failed], ["other"])
        self.assertEqual(cl(ev).status, "unknown")


class ReviewFindings(unittest.TestCase):
    """Independent review of gate semantics (2 December): each case was fail-open before."""

    def test_failed_gain_gate_cells_never_become_the_secondary_veto(self):
        # text/1 wall 1.09 spans parity (not primary harm); its failed gain gate must not make
        # it part of the "isolated secondary veto" or raise the worst ratio past 1.10.
        cells = target().cells[:1] + (
            cell("text", 1, "wall", 1.09, 0.98, 1.20),
            cell("text", 8, "rss", 0.85, 0.84, 0.86),
            cell("pattern", 1, "wall", 1.08, 1.03, 1.13),
        )
        ev = target(
            cells=cells,
            failed=(pt.Gate("text", 1, "gain"), pt.Gate("pattern", 1, "secondary-timing")),
        )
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
        summary = {
            "local_criteria_met": False,
            "results": [],
            "secondary_losses": [{"arm": "c", "corpus": "text", "threads": 2}],
        }
        ev = pt.from_paired_summary(
            summary,
            [],
            source="s",
            arm="c",
            candidate="a" * 40,
            base="b" * 40,
            controls=None,
            verified=True,
        )
        self.assertEqual([g.kind for g in ev.failed], ["other"])


class Tradeoff1819(unittest.TestCase):
    def setUp(self):
        self.ev, self.ctx = loaded()["#1819"]

    def test_replayed_stop(self):
        ev = self.ev
        self.assertEqual((ev.verdict, ev.parity), ("STOP", (36, 36)))
        self.assertEqual(
            [(g.corpus, g.threads, g.kind) for g in ev.failed], [("pattern", 1, "secondary-timing")]
        )
        p1 = [c for c in ev.cells if (c.corpus, c.threads, c.metric) == ("pattern", 1, "wall")][0]
        self.assertEqual(round(p1.point, 4), 1.1225)

    def test_projection_exposes_successor_blocker(self):
        d = pt.classify(self.ev, self.ctx)
        self.assertEqual(
            (d.evidence_class, d.route, d.status),
            ("tradeoff", "production-admission", "suppressed"),
        )
        self.assertIn(
            "segmented-scratch-rss-trim-rescue paths held by segmented-scratch-decoupled-flush-rescue",
            d.action,
        )
        self.assertTrue(any("text/1 rss 0.8375" in r for r in d.reasons))

    def test_free_successor_is_the_remedy(self):
        d = pt.classify(self.ev, dataclasses.replace(self.ctx, conflicts={}))
        self.assertEqual(
            d.action, "`frontier.py claim segmented-scratch-rss-trim-rescue --by AGENT`"
        )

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
        cells = tuple(
            dataclasses.replace(c, point=1.07, lo=1.04, hi=1.10) if c.corpus == "pattern" else c
            for c in target().cells
        )
        self.assertEqual(cl(target(cells=cells)).route, "tradeoff-assessment")

    def test_hard_failure_with_many_passes(self):
        passes = tuple(
            cell(c, t, m, 1.0, 0.99, 1.01)
            for c in ("records", "random", "runs", "onebyte")
            for t in (1, 4, 8, 10)
            for m in ("wall", "rss")
        )
        d = cl(target(parity=(35, 36), cells=target().cells + passes))
        self.assertEqual(d.status, "none")
        self.assertIn("parity 35/36", d.reasons[0])

    def test_primary_harm_no_gain_widespread_void_unknown_stale(self):
        harm = target(failed=(pt.Gate("text", 4, "primary-timing"),))
        self.assertEqual(cl(harm).status, "none")
        nogain = target(cells=tuple(c for c in target().cells if c.metric != "rss"))
        self.assertIn("no material", cl(nogain).reasons[0])
        wide = target(
            failed=(
                pt.Gate("pattern", 1, "secondary-timing"),
                pt.Gate("runs", 1, "secondary-timing"),
            )
        )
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
        lines = pt.format_lines(pt.project(list(loaded().values())))
        self.assertTrue(lines[1].startswith("## Performance trade-off pressure"))
        self.assertTrue(any(line.startswith("- SUPPRESSED escalation #2274") for line in lines))
        self.assertEqual(
            pt.format_lines([cl(target(verdict="PASS", failed=()))])[-1], "- nothing sensed"
        )


C1795 = "2a9ba07bcb5a749719975983b3902b9df9e4f082"
V1 = "ff332dbbf84c702e2f2142f19c551ff7c306e566"
V2 = "6908d990ae94ec0648a7902d3aacd31633771e2e"


def aux(**kw):
    """A synthetic auxiliary-only STOP shaped like #1795 without its unchanged-route flag."""
    base = dict(
        source="synthetic",
        instrument="target",
        verdict="STOP",
        candidate=C1795,
        base="b" * 40,
        verified=True,
        parity=(38, 38),
        errors_ok=True,
        cells=(
            cell("wikidata", 1, "wall", 0.9609, 0.9486, 0.9734),
            cell("wikidata", 1, "rss", 0.988, 0.955, 1.022),
            cell("runs", 8, "wall", 1.0102, 0.9887, 1.0321),
        ),
        failed=(pt.Gate("runs", 8, "auxiliary"),),
    )
    base.update(kw)
    return pt.Evidence(**base)


def find(cells, corpus, threads, metric, scope_part=""):
    return [
        c
        for c in cells
        if (c.corpus, c.threads, c.metric) == (corpus, threads, metric) and scope_part in c.scope
    ]


class AuxiliaryClass(unittest.TestCase):
    """PERFORMANCE-POLICY §2b: established gain vetoed only by a target stricter than §1–2."""

    def test_2313_pooled_adapter_reproduces_the_frozen_decision(self):
        ev, ctx = loaded()["#2313"]
        want = {
            ("default", 1): (0.9161, 0.8869, 0.9440),
            ("default", 4): (0.9177, 0.8965, 0.9398),
            ("jcc", 1): (0.9388, 0.8997, 0.9934),
            ("jcc", 4): (0.9415, 0.9058, 0.9840),
        }
        for (build, t), (p, lo, hi) in want.items():
            (c,) = find(ev.cells, "wikidata", t, "cpu", f"mibz2-workers-lazy {build}")
            self.assertEqual((round(c.point, 4), round(c.lo, 4), round(c.hi, 4)), (p, lo, hi))
        (g,) = find(ev.cells, "text", 1, "wall", "mibz2-workers-lazy default")
        self.assertEqual((round(g.point, 4), round(g.lo, 4)), (1.0509, 1.0005))
        self.assertEqual(ev.verdict, "STOP")
        self.assertEqual(
            sorted((g.corpus, g.threads, g.kind) for g in ev.failed),
            [("wikidata", 1, "auxiliary"), ("wikidata", 4, "auxiliary")],
        )
        self.assertEqual(ev.parity, (42, 42))
        self.assertTrue(ev.controls_declared)
        self.assertTrue(all(c.control for c in ev.cells if c.scope.startswith("mibz2 ")))

    def test_2313_replay_is_unknown_with_the_real_blocker(self):
        ev, ctx = loaded()["#2313"]
        d = pt.classify(ev, ctx)
        self.assertEqual((d.evidence_class, d.status), ("auxiliary", "unknown"))
        self.assertIn("identity verification", d.reasons[0])
        self.assertTrue(any("PR #2405" in r and "lineage" in r for r in d.reasons))
        # Identity supplied: the measured V1 is not the authorised current V2.
        d = pt.classify(dataclasses.replace(ev, verified=True), ctx)
        self.assertIn("stale", d.reasons[0])
        # Were V1 current, its local text/1 primary flag still decides nothing but is not ignored.
        d = pt.classify(
            dataclasses.replace(ev, verified=True),
            dataclasses.replace(ctx, current={"candidate": V1, "base": ev.base}),
        )
        self.assertEqual(d.status, "unknown")
        self.assertIn("local primary flag", d.reasons[0])
        self.assertIn("text/1", d.reasons[0])

    def test_2313_without_the_flag_signals_ordinary_validation_not_admission(self):
        ev, ctx = loaded()["#2313"]
        cells = tuple(c for c in ev.cells if not (c.corpus == "text" and c.lo > 1.0))
        ev = dataclasses.replace(ev, verified=True, cells=cells)
        ctx = dataclasses.replace(ctx, current={"candidate": V1, "base": ev.base}, successors=[])
        d = pt.classify(ev, ctx)
        self.assertEqual((d.status, d.route), ("signal", "production-validation"))
        self.assertTrue(any("local diagnostic" in r for r in d.risks))
        cpu_only = dataclasses.replace(ev, cells=tuple(c for c in cells if c.metric != "wall"))
        d = pt.classify(cpu_only, ctx)
        self.assertEqual(d.route, "production-validation")
        self.assertTrue(any("wall-time gain unknown" in r for r in d.risks))
        # The successor's recorded blocker suppresses; it is never a second demand.
        _, live = loaded()["#2313"]
        blocked = dataclasses.replace(live, current={"candidate": V1, "base": ev.base})
        d = pt.classify(ev, blocked)
        self.assertEqual(d.status, "suppressed")
        self.assertIn("lineage", d.action)

    def test_1795_findings_adapter_and_unchanged_route_flag(self):
        ev, ctx = loaded()["#1795"]
        self.assertTrue(ev.verified)
        self.assertEqual(ev.parity, (38, 38))
        self.assertEqual(
            sorted((g.corpus, g.threads, g.kind) for g in ev.failed),
            [("onebyte", 8, "auxiliary"), ("pattern", 1, "auxiliary"), ("runs", 8, "auxiliary")],
        )
        d = pt.classify(ev, ctx)
        self.assertEqual((d.evidence_class, d.status), ("auxiliary", "unknown"))
        self.assertIn("declared primary control shows established harm", d.reasons[0])
        self.assertIn("wikidata/1 mibz2 wall 1.0090", d.reasons[0])
        self.assertTrue(any("a6b-overlay-dict-route-scoped-rescue" in r for r in d.reasons))
        # Undeclared, the same cell is a genuine primary loss on the target instrument.
        bare = dataclasses.replace(
            ev, cells=tuple(dataclasses.replace(c, control=False) for c in ev.cells)
        )
        self.assertEqual(pt.classify(bare, ctx).status, "none")
        # Without that cell the established target wall gain exposes the admission route.
        clean = dataclasses.replace(ev, cells=tuple(c for c in ev.cells if not c.harm))
        d = pt.classify(clean, ctx)
        self.assertEqual((d.status, d.route), ("signal", "production-admission"))
        self.assertIn("a6b-overlay-dict-route-scoped-rescue", d.action)
        self.assertTrue(
            any(
                "primary wall gain beyond noise: wikidata/1 mibz2-workers-lazy" in r
                for r in d.reasons
            )
        )

    def test_1795_tamper_and_stale_fail_closed(self):
        ev, ctx = loaded()["#1795"]
        moved = dataclasses.replace(ctx, current={"candidate": OTHER, "base": ev.base})
        self.assertIn("stale", pt.classify(ev, moved).reasons[0])
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp) / "fx"
            shutil.copytree(FIX, root)
            prov = root / "1795" / "provenance.json"
            data = json.loads(prov.read_text())
            data["head"] = OTHER
            prov.write_text(json.dumps(data))
            m = json.loads((root / "manifest.json").read_text())
            item = next(i for i in m["items"] if i["source"] == "#1795")
            item["files"]["provenance"][1] = pt.sha256_bytes(prov.read_bytes())
            (root / "manifest.json").write_text(json.dumps(m))
            tampered = {e.source: e for e, _ in pt.load_manifest(root)}["#1795"]
            self.assertIs(tampered.verified, False)
            self.assertNotEqual(tampered.identity, ev.identity)

    def test_gate_bounds_decide_auxiliary_from_structure_only(self):
        summary = {
            "verdict": "STOP",
            "gates": {
                "pattern/1 secondary wall <= 1.010": False,
                "text/1 no primary wall loss": True,
            },
            "cells": {
                "pattern/1": {"wall_ratio_ci": [1.012, 0.97, 1.05]},
                "text/1": {"wall_ratio_ci": [0.95, 0.93, 0.97]},
            },
        }
        kw = dict(source="s", candidate=C1795, base="b" * 40, parity=(1, 1), verified=True)
        ev = pt.from_gate_summary(summary, **kw)
        self.assertEqual(ev.failed, (pt.Gate("pattern", 1, "auxiliary"),))
        self.assertEqual(pt.evidence_class(ev), "auxiliary")
        summary["cells"]["pattern/1"]["wall_ratio_ci"] = [1.06, 1.02, 1.10]
        self.assertEqual(pt.from_gate_summary(summary, **kw).failed[0].kind, "secondary-timing")
        summary["gates"] = {"pattern/1 secondary wall <= 1.050": False}
        summary["cells"]["pattern/1"]["wall_ratio_ci"] = [1.04, 1.02, 1.06]
        self.assertEqual(pt.from_gate_summary(summary, **kw).failed[0].kind, "secondary-timing")
        self.assertEqual(
            pt._finding_gate("rule 3: mibz2/runs/8 wall 1.0102 > 1.01").kind, "auxiliary"
        )
        self.assertEqual(
            pt._finding_gate("rule 3: mibz2/runs/8 wall 1.0602 > 1.01").kind, "secondary-timing"
        )
        self.assertEqual(pt._finding_gate("rule 2: mibz2/text/1 wall 1.0102 > 1.01").kind, "other")
        self.assertEqual(
            pt._finding_gate("rule 2: mibz2/text/1 wall 1.0102 > 1.0").kind, "primary-timing"
        )
        self.assertEqual(pt._finding_gate("rule 4: mibz2/text/1 rss 1.03 > 1.02").kind, "auxiliary")
        # §2 rule 4 (14 December 2026) sets no numeric memory veto: every registered bound is a target
        self.assertEqual(pt._finding_gate("rule 4: mibz2/text/1 rss 1.12 > 1.02").kind, "auxiliary")
        self.assertEqual(pt._finding_gate("guard exceeded somewhere").kind, "other")
        no_findings = pt.from_findings_summary(
            {"verdict": "STOP", "cells": {}},
            [],
            {},
            **{k: v for k, v in kw.items() if k != "parity"},
        )
        self.assertEqual(no_findings.failed[0].kind, "other")

    def test_negative_and_mixed(self):
        self.assertEqual((cl(aux()).status, cl(aux()).route), ("signal", "production-admission"))
        mixed = aux(failed=(pt.Gate("runs", 8, "auxiliary"), pt.Gate("text", 1, "primary-timing")))
        self.assertNotEqual(pt.evidence_class(mixed), "auxiliary")
        self.assertEqual(cl(aux(parity=(37, 38))).status, "none")
        flat = aux(
            cells=(
                cell("wikidata", 1, "wall", 0.99, 0.97, 1.01),
                cell("runs", 8, "wall", 1.0102, 0.98, 1.03),
            )
        )
        self.assertEqual(cl(flat).status, "none")
        heavy = aux(cells=aux().cells + (cell("pattern", 1, "wall", 1.07, 1.01, 1.12),))
        d = cl(heavy)
        self.assertEqual(d.status, "unknown")
        self.assertIn("rule 3", d.reasons[-1])
        self.assertEqual(cl(aux(verdict="PASS", failed=())).status, "none")
        self.assertEqual(pt.classify(aux(), ctx_for(aux(), target_verdicts=None)).status, "unknown")
        held = [{"claim": "x", "status": "open", "holder": "peer"}]
        self.assertEqual(cl(aux(), successors=held).status, "suppressed")
        ev = aux()
        self.assertEqual(
            pt.classify(ev, ctx_for(ev, dispositions={ev.identity: "deferred"})).status, "relieved"
        )
        # A local auxiliary STOP whose exact target verdict already stands is answered.
        loc = aux(instrument="local")
        self.assertEqual(cl(loc, target_verdicts={C1795: "STOP"}).status, "none")
        self.assertEqual(cl(loc).route, "production-validation")

    def test_original_classes_unchanged_by_the_third(self):
        got = {ev.source: pt.classify(ev, ctx) for ev, ctx in loaded().values()}
        self.assertEqual(
            (got["#1819"].evidence_class, got["#1819"].status), ("tradeoff", "suppressed")
        )
        self.assertEqual(
            (got["#2274"].evidence_class, got["#2274"].status), ("escalation", "suppressed")
        )


TODAY_1819 = [  # master 9ddd61d8, 13 December 2026
    {
        "claim": "segmented-scratch-rss-trim-rescue",
        "status": "done",
        "pr": 2341,
        "disposition": "merged #2341, reverted by #2394 on the v0.5.24 §3.5 i9 STOP",
    },
    {"claim": "segmented-scratch-decoupled-flush-rescue", "status": "done"},
]


class TerminalSuccessors(unittest.TestCase):
    """A taken (done) or closed (dropped) route is a disposition, never a fresh action."""

    def setUp(self):
        self.ev, self.ctx = loaded()["#1819"]

    def test_1819_with_todays_successors_is_discharged_and_named(self):
        d = pt.classify(self.ev, dataclasses.replace(self.ctx, successors=TODAY_1819, conflicts={}))
        self.assertEqual((d.status, d.route), ("suppressed", "production-admission"))
        self.assertEqual(d.action, "discharged by segmented-scratch-rss-trim-rescue; no new demand")
        self.assertIn("reverted by #2394", d.reasons[-1])
        # Before this fix, `_route` skipped `done` and fell through to a fresh production-admission.
        self.assertNotIn("under an ordinary claim", d.action)

    def test_any_terminal_successor_discharges_even_beside_an_open_one(self):
        succ = [{"claim": "alt", "status": "open"}, {"claim": "taken", "status": "dropped"}]
        d = pt.classify(self.ev, dataclasses.replace(self.ctx, successors=succ, conflicts={}))
        self.assertEqual((d.status, d.action), ("suppressed", "discharged by taken; no new demand"))

    def test_terminal_successor_discharges_every_class_and_owner_route(self):
        done = [{"claim": "x", "status": "done"}]
        self.assertEqual(cl(local(), successors=done).status, "suppressed")
        self.assertEqual(cl(aux(), successors=done).status, "suppressed")
        self.assertEqual(cl(target(), successors=done).route, "needs_louis")
        self.assertEqual(cl(target(), successors=done).status, "suppressed")
        self.assertEqual(cl(target()).status, "signal")  # without a successor the exposure stands

    def test_review_and_unobserved_successors_never_fall_through(self):
        d = pt.classify(
            self.ev,
            dataclasses.replace(
                self.ctx, successors=[{"claim": "r", "status": "review"}], conflicts={}
            ),
        )
        self.assertEqual(d.status, "suppressed")
        self.assertIn("in review", d.action)
        for status in (None, "mystery"):
            d = pt.classify(
                self.ev,
                dataclasses.replace(
                    self.ctx, successors=[{"claim": "u", "status": status}], conflicts={}
                ),
            )
            self.assertEqual(d.status, "suppressed")
            self.assertIn("unknown: successor state unobserved for u", d.action)

    def test_material_change_still_reopens(self):
        ctx = dataclasses.replace(self.ctx, successors=TODAY_1819, conflicts={})
        moved = dataclasses.replace(self.ev, candidate=OTHER)
        ctx = dataclasses.replace(
            ctx, current={"candidate": OTHER, "base": self.ev.base}, successors=[]
        )
        self.assertEqual(pt.classify(moved, ctx).status, "signal")


def _live(lease):
    return lease.get("live", False)


class LiveContext(unittest.TestCase):
    """The brief hook re-reads successors from shared state; the snapshot never recruits."""

    def setUp(self):
        self.ev, self.ctx = loaded()["#1819"]
        self.claims = {
            "segmented-scratch-rss-trim-rescue": {"status": "done", "pr": 2341},
            "segmented-scratch-decoupled-flush-rescue": {"status": "done"},
        }

    def live(self, **kw):
        base = dict(claims=self.claims, all_holds={}, live=_live)
        base.update(kw)
        return pt.live_context(self.ctx, **base)

    def test_todays_state_replaces_the_snapshot(self):
        ctx = self.live()
        self.assertEqual([s["status"] for s in ctx.successors], ["done", "done"])
        self.assertEqual(ctx.conflicts, {})  # the snapshot's held paths are not carried over
        d = pt.classify(self.ev, ctx)
        self.assertEqual(d.status, "suppressed")
        self.assertIn("card status done, PR #2341", d.reasons[-1])

    def test_missing_card_is_unobserved_and_suppresses(self):
        ctx = self.live(claims={})
        self.assertEqual([s["status"] for s in ctx.successors], [None, None])
        self.assertIn("unknown: successor state unobserved", pt.classify(self.ev, ctx).action)

    def test_live_holder_conflict_and_flag_are_read(self):
        claims = {
            "segmented-scratch-rss-trim-rescue": {"status": "open", "owned_paths": ["src/a.rs"]},
            "segmented-scratch-decoupled-flush-rescue": {"status": "idea"},
        }
        holds = {
            "segmented-scratch-decoupled-flush-rescue": ("s", {"holder": "codex", "live": True}),
            "gone": ("s", {"holder": "old", "live": False}),
        }
        seen = []

        def conflicts(cid, paths, mechs, all_holds):
            seen.append((cid, paths))
            return [("other", "antigravity", paths)]

        ctx = self.live(
            claims=claims,
            all_holds=holds,
            conflicts=conflicts,
            flagged=lambda cid: cid == "segmented-scratch-decoupled-flush-rescue",
        )
        self.assertEqual(seen, [("segmented-scratch-rss-trim-rescue", ["src/a.rs"])])
        self.assertEqual(
            ctx.conflicts, {"segmented-scratch-rss-trim-rescue": "other (antigravity)"}
        )
        self.assertEqual(ctx.successors[1]["holder"], "codex")
        self.assertEqual(ctx.flags, frozenset({"segmented-scratch-decoupled-flush-rescue"}))
        d = pt.classify(self.ev, ctx)
        self.assertEqual(d.status, "suppressed")
        self.assertIn("paths held by other (antigravity)", d.action)
        free = self.live(claims=claims, conflicts=lambda *a: [])
        self.assertEqual(
            pt.classify(self.ev, free).action,
            "`frontier.py claim segmented-scratch-rss-trim-rescue --by AGENT`",
        )

    def test_snapshot_blocker_is_kept_and_labelled_unless_terminal(self):
        ev, ctx = loaded()["#2313"]
        claims = {"default-a5a6a-fast-build": {"status": "idea", "pr": 2405}}
        row = pt.live_context(ctx, claims=claims, all_holds={}, live=_live).successors[0]
        self.assertTrue(row["blocker"].startswith("(snapshot) PR #2405"))
        claims["default-a5a6a-fast-build"]["status"] = "done"
        row = pt.live_context(ctx, claims=claims, all_holds={}, live=_live).successors[0]
        self.assertNotIn("blocker", row)
        self.assertEqual(row["disposition"], "card status done, PR #2405")

    def test_format_tradeoff_never_breaks_and_reads_the_pinned_manifest(self):
        class F:
            REPO = FIX.parents[2]
            live = staticmethod(_live)

            @staticmethod
            def open_flags():
                return []

            @staticmethod
            def _flag_matches(h, cid, card):
                return False

        claims = dict(
            self.claims,
            **{
                "low-thread-open-unification": {"status": "open"},
                "a6b-overlay-dict-route-scoped-rescue": {"status": "done"},
                "default-a5a6a-fast-build": {"status": "done"},
            },
        )
        lines = pt.format_tradeoff(F, claims, {})
        self.assertTrue(lines[1].startswith("## Performance trade-off pressure"))
        self.assertTrue(
            any(
                line.startswith("- SUPPRESSED tradeoff #1819") and "discharged" in line
                for line in lines
            ),
            lines,
        )
        self.assertTrue(any(line.startswith("- SIGNAL escalation #2274") for line in lines), lines)
        self.assertIn("read live", lines[-1])
        broken = pt.format_tradeoff(object(), claims, {})
        self.assertEqual(len(broken), 3)
        self.assertIn("UNKNOWN: trade-off reader unavailable", broken[-1])


C0A27 = "0a276e1a2ae1f0aa5fe681b0208c5b857f87f5e1"


def first_touch(**kw):
    """A target STOP shaped like the whole-output first-touch r1 readback (#3255; §2d example)."""
    base = dict(
        source="synthetic",
        instrument="target",
        verdict="STOP",
        candidate=C0A27,
        base="b" * 40,
        verified=True,
        parity=(48, 48),
        errors_ok=True,
        cells=(
            cell("wikidata", 10, "wall", 0.818, 0.807, 0.828),
            cell("wikidata", 10, "cpu", 1.0285, 1.021, 1.036),
            cell("wikidata", 10, "rss", 1.004, 1.001, 1.007),
            cell("wikidata", 4, "wall", 1.008, 0.995, 1.021),
            cell("wikidata", 4, "cpu", 1.008, 0.996, 1.020),
            cell("text", 4, "wall", 1.016, 0.995, 1.037),
            cell("text", 4, "cpu", 1.053, 1.031, 1.076),
            cell("random", 4, "wall", 1.016, 1.007, 1.026),
            cell("random", 10, "wall", 1.024, 1.011, 1.037),
        ),
        failed=(pt._finding_gate("rule 5: mibz2/wikidata/10 cpu 1.0285 > 1.02"),),
    )
    base.update(kw)
    return pt.Evidence(**base)


class CpuIsWeighed(unittest.TestCase):
    """PERFORMANCE-POLICY §2d: a registered CPU bound is auxiliary; primary CPU cost is weighed."""

    def test_cpu_bounds_are_auxiliary_wall_bounds_keep_their_kind(self):
        self.assertEqual(
            pt._finding_gate("rule 5: mibz2/wikidata/10 cpu 1.0285 > 1.02").kind, "auxiliary"
        )
        self.assertEqual(
            pt._finding_gate("rule 5: mibz2/random/4 cpu 1.031 > 1.02").kind, "auxiliary"
        )
        self.assertEqual(
            pt._finding_gate("rule 2: mibz2/wikidata/10 wall 1.03 > 1.02").kind, "other"
        )
        self.assertEqual(
            pt._finding_gate("rule 2: mibz2/wikidata/10 wall 1.03 > 1.0").kind, "primary-timing"
        )

    def test_first_touch_r1_is_a_signal_with_the_weighing(self):
        ev = first_touch()
        self.assertEqual(pt.evidence_class(ev), "auxiliary")
        d = cl(ev)
        self.assertEqual((d.status, d.route), ("signal", "production-admission"))
        self.assertTrue(any("primary wall gain beyond noise: wikidata/10" in r for r in d.reasons))
        self.assertIn(
            "§2d weighing wikidata/10: conservative wall reduction 17.2% vs CPU increase 3.6%",
            d.risks,
        )
        self.assertTrue(any("no matching wall gain" in r and "text/4 cpu" in r for r in d.risks))

    def test_cpu_not_outweighed_is_unknown_not_signal(self):
        cells = tuple(
            cell("wikidata", 10, "cpu", 1.06, 1.04, 1.08)
            if (c.corpus, c.threads, c.metric) == ("wikidata", 10, "cpu")
            else c
            for c in first_touch().cells
        )
        cells = tuple(
            cell("wikidata", 10, "wall", 0.96, 0.94, 0.98)
            if (c.corpus, c.threads, c.metric) == ("wikidata", 10, "wall")
            else c
            for c in cells
        )
        d = cl(first_touch(cells=cells))
        self.assertEqual(d.status, "unknown")
        self.assertTrue(any("disproportionate" in r for r in d.reasons))

    def test_one_strong_cell_does_not_cover_a_marginal_one(self):
        # Wikidata 10T stays disproportionate; text 10T gains ~1% wall for +35% CPU.
        cells = first_touch().cells + (
            cell("text", 10, "wall", 0.985, 0.980, 0.990),
            cell("text", 10, "cpu", 1.33, 1.30, 1.35),
        )
        d = cl(first_touch(cells=cells))
        self.assertEqual(d.status, "unknown")
        self.assertTrue(any("not disproportionate" in r and "text/10" in r for r in d.risks))
        self.assertTrue(any("§2d weighing wikidata/10" in r and "not" not in r for r in d.risks))

    def test_primary_wall_loss_outside_the_envelope_still_decides(self):
        # §2 rule 2 (workload-weighted): text more than 5% slower is outside the delegated envelope
        cells = first_touch().cells + (cell("text", 10, "wall", 1.08, 1.06, 1.10),)
        d = cl(first_touch(cells=cells))
        self.assertEqual(d.status, "none")
        self.assertIn("genuine primary loss", d.reasons[0])
        self.assertIn("text/10 wall", d.reasons[0])
        # and any Wikidata loss is never delegated
        cells = first_touch().cells + (cell("wikidata", 2, "wall", 1.03, 1.01, 1.05),)
        self.assertEqual(cl(first_touch(cells=cells)).status, "none")

    def test_delegation_never_clears_a_wikidata_gate(self):
        # #3339 review 6332386322: a Wikidata no-loss gate at bound 1.0 fails while its interval
        # spans parity; the text loss is delegated, but the Wikidata gate stays decisive.
        cells = (
            cell("wikidata", 8, "wall", 0.80, 0.78, 0.82),
            cell("wikidata", 1, "wall", 1.008, 0.99, 1.026),
            cell("text", 4, "wall", 1.03, 1.01, 1.05),
        )
        failed = (pt.Gate("wikidata", 1, "primary-timing"), pt.Gate("text", 4, "primary-timing"))
        d = cl(first_touch(cells=cells, failed=failed))
        self.assertEqual(d.status, "none")
        self.assertIn("primary timing gate wikidata/1", d.reasons[0])
        self.assertNotIn("text/4", d.reasons[0])

    def test_text_loss_inside_the_envelope_is_weighed_not_decisive(self):
        # first-touch's release-screen shape: Wikidata 10T 0.818 [0.807, 0.828] vs text 10T +3%
        cells = first_touch().cells + (cell("text", 10, "wall", 1.03, 1.01, 1.05),)
        d = cl(first_touch(cells=cells))
        self.assertEqual((d.status, d.route), ("signal", "production-admission"))
        self.assertTrue(
            any(r.startswith("§2 rule 2 delegated") and "text 10T 1.0300" in r for r in d.risks),
            d.risks,
        )


INV = "decoder-composition--whole-output-first-touch-production"
LEASE = {
    "holder": "claude-code",
    "mechanisms": ["decode-parallel-output-assembly"],
    "question": "Production validation of 0a276e1a",
}


class CooperativeIntake(unittest.TestCase):
    """Seam 3: a returned cooperative bundle enters the sensor from its raw samples."""

    def setUp(self):
        self.ev, self.ctx = loaded()["#3255 r1"]
        self.item = next(
            i
            for i in json.loads((FIX / "manifest.json").read_text())["items"]
            if i["source"] == "#3255 r1"
        )

    def cell(self, corpus, threads, metric):
        return next(
            c for c in self.ev.cells if (c.corpus, c.threads, c.metric) == (corpus, threads, metric)
        )

    def test_r1_reproduces_the_frozen_scorer(self):
        # research/decode-parallel-prefault-output/score.py on the same bundle: RESCUE SPENT,
        # failing only "CPU geo<=1.02 W10"; the table's geo means and intervals to 4 places.
        ev = self.ev
        self.assertEqual(
            (ev.verdict, ev.verified, ev.parity, ev.errors_ok), ("FAIL", True, (3, 3), True)
        )
        self.assertEqual(ev.failed, (pt.Gate("wikidata", 10, "auxiliary"),))
        for (corpus, t, metric), want in {
            ("wikidata", 10, "wall"): (0.8177, 0.8074, 0.8281),
            ("wikidata", 10, "cpu"): (1.0285, 1.0209, 1.0361),
            ("wikidata", 4, "wall"): (1.0084, 0.9906, 1.0266),
            ("random", 4, "rss"): (1.1375, 1.1301, 1.1449),
        }.items():
            c = self.cell(corpus, t, metric)
            self.assertEqual(
                tuple(round(x, 4) for x in (c.point, c.lo, c.hi)), want, (corpus, t, metric)
            )
        self.assertEqual(pt.evidence_class(ev), "auxiliary")

    def _score(self, rule=None, mutate=None):
        root = FIX
        got = pt._bundle_members(
            root / self.item["files"]["bundle"][0],
            {"plan.json", "identity.json", "roles.json", "completeness.json"},
        )
        plan = json.loads(got["plan.json"])
        recs = [json.loads(got[k]) for k in sorted(got) if k.startswith("batch-")]
        if mutate:
            mutate(plan, recs)
        it = self.item
        return pt.from_cooperative(
            plan,
            recs,
            source="t",
            candidate=it["candidate"],
            base=it["base"],
            ref_arm=it["ref_arm"],
            cand_arm=it["cand_arm"],
            corpora=it["corpora"],
            rule=rule or it["rule"],
            verified=True,
        )

    def test_r1_reads_as_accepted_memory_and_a_held_production_route(self):
        # With the amended rule 4 (#3313): no memory veto; MiB measured, so only allocation remains.
        self.assertEqual(
            {k[:2]: round(v, 1) for k, v in self.ev.rss_mib if k[0] != "wikidata"},
            {("text", 4): 3.9, ("text", 10): 2.5, ("random", 4): 3.1, ("random", 10): 3.0},
        )
        ctx = pt.live_context(
            self.ctx,
            claims={"decoder-composition": {"status": "open", "programme": True}},
            all_holds={INV: ("s", {**LEASE, "live": True})},
            live=_live,
        )
        d = pt.classify(self.ev, ctx)
        self.assertEqual(
            (d.status, d.evidence_class, d.route),
            ("suppressed", "auxiliary", "production-admission"),
        )
        self.assertEqual(d.action, f"{INV} held by claude-code; do not duplicate")
        memory = [r for r in d.risks if "rule 4" in r]
        self.assertIn("+3.9 MiB", memory[0])
        self.assertTrue(memory[-1].endswith("once the PR shows bounded allocation"))

    def test_minimum_effect_stop_is_auxiliary_and_stops(self):
        rule = copy.deepcopy(self.item["rule"])
        rule["bounds"][0]["max"] = 0.80  # W10 median 0.8177 now above the minimum effect
        ev = self._score(rule)
        self.assertEqual(ev.verdict, "STOP")
        self.assertTrue(all(g.kind == "auxiliary" for g in ev.failed))

    def test_loss_and_primary_guard_keep_their_kinds(self):
        rule = {
            "bounds": [
                {
                    "rule": 1,
                    "corpus": "random",
                    "threads": 10,
                    "metric": "wall",
                    "stat": "point",
                    "max": 1.0,
                    "kind": "loss",
                    "on_fail": "FAIL",
                },
                {
                    "rule": 2,
                    "corpus": "text",
                    "threads": 4,
                    "metric": "wall",
                    "stat": "point",
                    "max": 1.0,
                    "kind": "guard",
                    "on_fail": "FAIL",
                },
                {
                    "rule": 3,
                    "corpus": "random",
                    "threads": 10,
                    "metric": "wall",
                    "stat": "point",
                    "max": 1.01,
                    "kind": "guard",
                    "on_fail": "FAIL",
                },
            ]
        }
        kinds = [g.kind for g in self._score(rule).failed]
        self.assertEqual(kinds, ["secondary-timing", "other", "auxiliary"])

    def test_unverifiable_inputs_are_incomplete_never_partly_read(self):
        def drop(plan, recs):
            recs[1]["samples"].pop()

        def foreign_hash(plan, recs):
            recs[0]["samples"][0]["hash"] = "0" * 16

        for mutate in (drop, foreign_hash):
            ev = self._score(mutate=mutate)
            self.assertEqual(ev.verdict, "INCOMPLETE", mutate.__name__)
            self.assertEqual(ev.cells, ())
        bad = {
            "bounds": [
                {
                    "rule": 9,
                    "corpus": "pattern",
                    "threads": 10,
                    "metric": "wall",
                    "stat": "point",
                    "max": 1.0,
                    "kind": "loss",
                    "on_fail": "FAIL",
                }
            ]
        }
        self.assertEqual(self._score(bad).verdict, "INCOMPLETE")
        mib = {
            "bounds": [
                {
                    "rule": 9,
                    "corpus": "text",
                    "threads": 4,
                    "metric": "wall",
                    "stat": "mib_spread",
                    "max": 1.0,
                    "kind": "memory",
                    "on_fail": "FAIL",
                }
            ]
        }
        self.assertEqual(self._score(mib).verdict, "INCOMPLETE")

    def test_tampered_bundle_is_unverified(self):
        tmp = pathlib.Path(tempfile.mkdtemp())
        try:
            shutil.copytree(FIX, tmp / "fix")
            m = json.loads((tmp / "fix" / "manifest.json").read_text())
            m["items"] = [i for i in m["items"] if i["source"] == "#3255 r1"]
            m["items"][0]["pin"] = "f" * 40
            (tmp / "fix" / "manifest.json").write_text(json.dumps(m))
            ((ev, _),) = pt.load_manifest(tmp / "fix")
            self.assertIs(ev.verified, False)
            bundle = tmp / "fix" / self.item["files"]["bundle"][0]
            bundle.write_bytes(bundle.read_bytes() + b"\0")
            ((ev, _),) = pt.load_manifest(tmp / "fix")
            self.assertEqual((ev.verdict, ev.verified), ("INCOMPLETE", False))
        finally:
            shutil.rmtree(tmp)


class InvestigationSuccessor(unittest.TestCase):
    """A production route carried by a programme investigation, read from its lease."""

    CLAIMS = {"decoder-composition": {"status": "open", "programme": True}}

    def route(self, holds, **snap):
        ev = aux()
        ctx = ctx_for(ev, successors=[{"claim": INV, "pr": 3294, **snap}])
        ctx = pt.live_context(ctx, claims=self.CLAIMS, all_holds=holds, live=_live)
        return ctx, pt.classify(ev, ctx)

    def test_live_hold_suppresses(self):
        ctx, d = self.route({INV: ("s", {**LEASE, "live": True})})
        self.assertEqual(ctx.successors[0]["status"], "open")
        self.assertEqual(
            (d.status, d.action), ("suppressed", f"{INV} held by claude-code; do not duplicate")
        )

    def test_released_lease_names_its_exact_reentry(self):
        _ctx, d = self.route({INV: ("s", {**LEASE, "live": False})})
        self.assertEqual(d.status, "signal")
        self.assertIn(
            "`frontier.py claim decoder-composition --investigation whole-output-first-touch-production"
            " --mechanism decode-parallel-output-assembly",
            d.action,
        )

    def test_never_acquired_is_unobserved(self):
        _ctx, d = self.route({})
        self.assertEqual(d.status, "suppressed")
        self.assertIn("unknown: successor state unobserved", d.action)

    def test_recorded_disposition_is_terminal(self):
        _ctx, d = self.route(
            {INV: ("s", {**LEASE, "live": True})}, disposition="#3294 merged at abc"
        )
        self.assertEqual(d.status, "suppressed")
        self.assertIn("(recorded) #3294 merged at abc", " ".join(d.reasons))

    def test_a_double_dash_card_id_without_programme_is_a_card(self):
        claims = {"decoder-composition": {"status": "open"}}  # not a programme
        ev = aux()
        ctx = pt.live_context(
            ctx_for(ev, successors=[{"claim": INV}]), claims=claims, all_holds={}, live=_live
        )
        self.assertNotIn("investigation", ctx.successors[0])


class MemoryIsWeighed(unittest.TestCase):
    """PERFORMANCE-POLICY §2 rule 4, amended 14 December 2026: memory economy is weighed."""

    GAIN = cell("wikidata", 10, "wall", 0.818, 0.80, 0.83)  # #3294's substantial primary gain

    def aux(self, **kw):
        base = dict(
            source="s",
            instrument="target",
            verdict="STOP",
            candidate=C1819,
            base="b" * 40,
            verified=True,
            parity=(1, 1),
            errors_ok=True,
            cells=(
                self.GAIN,
                cell("text", 4, "rss", 1.14, 1.12, 1.16),
                cell("random", 4, "rss", 1.11, 1.10, 1.12),
            ),
            failed=(pt.Gate("text", 4, "auxiliary"), pt.Gate("random", 4, "auxiliary")),
        )
        base.update(kw)
        return pt.Evidence(**base)

    def test_growth_elsewhere_with_substantial_gain_is_accepted_by_rule(self):
        d = cl(self.aux())
        self.assertEqual((d.evidence_class, d.status), ("auxiliary", "signal"))
        self.assertTrue(any("peak RSS +14.0% at text/4" in r for r in d.risks))
        self.assertTrue(any("peak RSS +11.0% at random/4" in r for r in d.risks))
        rule = [r for r in d.risks if r.startswith("§2 rule 4: accepted by rule")]
        self.assertEqual(len(rule), 1)
        self.assertIn("wikidata/10 wall 0.8180", rule[0])
        self.assertIn("bounded allocation and at most 64 MiB", rule[0])

    def test_measured_absolute_and_bounded_allocation_complete_the_rule(self):
        d = cl(
            self.aux(
                allocation="bounded", rss_mib=((("text", 4, ""), 9.5), (("random", 4, ""), 3.0))
            )
        )
        self.assertTrue(any("+9.5 MiB" in r for r in d.risks))
        self.assertIn(
            "§2 rule 4: accepted by rule given the substantial primary gain "
            "wikidata/10 wall 0.8180 [0.8000, 0.8300]",
            d.risks,
        )

    def test_above_64_mib_or_small_gain_is_the_authors_weighing(self):
        big = cl(self.aux(rss_mib=((("text", 4, ""), 80.0),)))
        self.assertTrue(any("above 64 MiB" in r and "text/4" in r for r in big.risks))
        small = cl(
            self.aux(cells=(cell("wikidata", 10, "wall", 0.97, 0.96, 0.98),) + self.aux().cells[1:])
        )
        self.assertNotEqual(small.status, "none")
        self.assertTrue(any("no primary wall gain of at least 5%" in r for r in small.risks))

    def test_unbounded_growth_is_still_refused(self):
        d = cl(self.aux(allocation="unbounded"))
        self.assertEqual(d.status, "none")
        self.assertIn("unbounded memory growth", d.reasons[0])

    def test_registered_rss_bounds_are_targets(self):
        summary = {
            "verdict": "STOP",
            "gates": {"text/4 rss <= 1.100": False},
            "cells": {
                "text/4": {"rss_ratio_ci": [1.14, 1.12, 1.16]},
                "wikidata/10": {"wall_ratio_ci": [0.818, 0.80, 0.83]},
            },
        }
        ev = pt.from_gate_summary(
            summary, source="s", candidate=C1819, base="b" * 40, parity=(1, 1), verified=True
        )
        self.assertEqual(ev.failed, (pt.Gate("text", 4, "auxiliary"),))
        self.assertEqual(pt.evidence_class(ev), "auxiliary")

    def test_identity_unchanged_without_allocation_evidence(self):
        ev = self.aux()
        self.assertEqual(
            ev.identity, dataclasses.replace(ev, rss_mib=((("text", 4, ""), 1.0),)).identity
        )
        self.assertNotEqual(ev.identity, dataclasses.replace(ev, allocation="bounded").identity)


if __name__ == "__main__":
    unittest.main()
