"""Research-intent pressure: hermetic fixtures frozen before implementation.

Each case comes from the frozen stop test of frontier/claims/research-intent-pressure.toml.
The projection attracts one semantic assessment per programme identity from durable inputs;
it never decides intent, never self-triggers and never treats unknown as settled.
"""

import json
import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "frontier" / "tools"))
import research_intent as ri  # noqa: E402

PURPOSE = "docs/journal/2026-11-30-programme.md"
ATLAS = "frontier/atlas/README.md"
CATALOG = "frontier/atlas/catalog.json"
MODEL = "frontier/MODEL.md"
VALUATIONS = "frontier/atlas/valuations/README.md"
DISC = "frontier/claims/discovery.toml"
GOLF = "frontier/claims/golf.toml"
RENEWAL = "frontier/claims/renewal.toml"
OTHER = "frontier/claims/unrelated.toml"
LONE = "frontier/claims/lone-programme.toml"
POST = "docs/site/blog/2026-12-01-the-method.md"
STOP = "frontier/atlas/constructors/2026-12-02-route-stop.md"
DELTA = "frontier/deltas/2026-12-02-negative.md"


def card(
    cid,
    *,
    status="open",
    programme=True,
    question="Find exact products.",
    premises=(PURPOSE, ATLAS, CATALOG),
    links=(),
):
    c = {
        "id": cid,
        "status": status,
        "question": question,
        "why": "Lower wall time.",
        "stop_test": "Frozen.",
        "done_when": "Reviewed.",
        "premises": list(premises),
        "links": list(links),
    }
    if programme:
        c["programme"] = True
    return c


class Fixture:
    """A tiny immutable trunk: paths, blob ids and their texts."""

    def __init__(self):
        self.text = {
            PURPOSE: "# Programme\n\nPurpose: lower end-to-end decoder wall time.",
            ATLAS: "Atlas: product, constructor and valuation ledgers.",
            CATALOG: json.dumps({"schema": 1, "targets": [], "families": []}),
            MODEL: "Model: ideal parts.",
            VALUATIONS: "Valuation receipts.",
            STOP: "verdict: STOP (scoped route)",
            DELTA: "claim: golf\noutcome: done\nverdict: stop",
            POST: "Published text without links.",
        }
        self.cards = {
            DISC: card("discovery", links=[GOLF, RENEWAL, VALUATIONS]),
            GOLF: card("golf", question="Construct products cheaply.", links=[DISC, STOP]),
            RENEWAL: card(
                "renewal",
                status="idea",
                programme=False,
                question="Renew the model.",
                premises=[MODEL],
            ),
            OTHER: card(
                "unrelated",
                programme=False,
                question="Easier unrelated work.",
                premises=["docs/journal/2026-11-01-other.md"],
            ),
            LONE: card("lone-programme", premises=["frontier/CAPABILITIES.md"]),
        }
        self.extra = {}

    def blobs(self):
        out = {}
        for p, t in {**self.text, **self.extra}.items():
            out[p] = "b" + str(abs(hash(t)) % 10**12).zfill(12)
        for p, c in self.cards.items():
            out[p] = "c" + str(abs(hash(json.dumps(c, sort_keys=True))) % 10**12).zfill(12)
        return out

    def read(self, path):
        if path in self.extra:
            return self.extra[path]
        if path in self.text:
            return self.text[path]
        raise ValueError(f"{path} unavailable")

    def posts(self, blobs):
        return {p: s for p, s in blobs.items() if p.startswith("docs/site/blog/")}

    def build(self):
        blobs = self.blobs()
        cands, stats = ri.build(dict(self.cards), blobs, self.read, self.posts(blobs))
        return cands, stats

    def only(self):
        cands, _ = self.build()
        self_ = [c for c in cands.values() if c["kind"] == ri.KIND]
        assert len(self_) == 1, cands
        return self_[0]


def receipt(c, disposition, **extra):
    return {
        "topic": c["key"],
        "kind": ri.KIND,
        "evidence_fingerprint": c["evidence_fingerprint"],
        "inputs": dict(c["inputs"]),
        "disposition": disposition,
        "reason": "Read the programme, evidence and exposition.",
        **extra,
    }


class ProgrammeIdentityTests(unittest.TestCase):
    def test_duplicate_programme_claims_share_one_assessment(self):
        fx = Fixture()
        c = fx.only()
        self.assertEqual(c["users"], ["discovery", "golf"])
        self.assertIn(PURPOSE, c["purpose_sources"])
        # Stable key: independent of card order or a member's wording.
        fx.cards = dict(reversed(list(fx.cards.items())))
        self.assertEqual(fx.only()["key"], c["key"])
        fx.cards[GOLF] = {**fx.cards[GOLF], "question": "Construct products another way."}
        self.assertEqual(fx.only()["key"], c["key"])

    def test_programme_without_purpose_record_is_reported_not_assessed(self):
        _, stats = Fixture().build()
        self.assertEqual(stats["unrecorded"], ["lone-programme"])

    def test_members_include_linked_claims_once(self):
        c = Fixture().only()
        self.assertEqual(c["members"], ["discovery", "golf", "renewal"])


class AttractionTests(unittest.TestCase):
    def settled(self, fx, disposition="aligned", **extra):
        c = fx.only()
        r = receipt(c, disposition, **extra)
        self.assertEqual(ri.intent_state(c, r)[0], "settled")
        return r

    def test_no_assessment_attracts_a_check(self):
        state, reason = ri.intent_state(Fixture().only(), None)
        self.assertEqual(state, "check")
        self.assertIn("no current", reason)

    def test_methodology_lacking_exposition_is_an_observed_gap(self):
        c = Fixture().only()
        self.assertEqual(c["exposition"], [])
        self.assertTrue(any("exposition gap" in n for n in c["notes"]))
        self.assertEqual(ri.intent_state(c, None)[0], "check")

    def test_exposition_is_found_by_exact_source_citation(self):
        fx = Fixture()
        fx.text[POST] = f"See [the programme]({PURPOSE.replace('docs/', '../../')}) and {PURPOSE}."
        c = fx.only()
        self.assertEqual(c["exposition"], [POST])
        self.assertFalse(any("exposition gap" in n for n in c["notes"]))

    def test_editorial_discovery_of_proxy_shift_reopens(self):
        fx = Fixture()
        r = self.settled(fx)
        fx.extra["frontier/editorial/aaaaaaaaaaaaaaaaaaaaaaaa.json"] = json.dumps(
            {
                "topic": "aaaaaaaaaaaaaaaaaaaaaaaa",
                "disposition": "update",
                "reason": "r",
                "research_intent": {
                    "programmes": ["golf"],
                    "observation": "The article now optimises compactness alone.",
                },
            }
        )
        state, reason = ri.intent_state(fx.only(), r)
        self.assertEqual(state, "check")
        self.assertIn("observations", reason)

    def test_editorial_receipt_without_intent_observation_is_ignored(self):
        fx = Fixture()
        r = self.settled(fx)
        fx.extra["frontier/editorial/bbbbbbbbbbbbbbbbbbbbbbbb.json"] = json.dumps(
            {"topic": "bbbbbbbbbbbbbbbbbbbbbbbb", "disposition": "covered", "reason": "r"}
        )
        self.assertEqual(ri.intent_state(fx.only(), r)[0], "settled")

    def test_changed_claim_without_article_change_reopens(self):
        fx = Fixture()
        r = self.settled(fx)
        fx.cards[GOLF] = {**fx.cards[GOLF], "question": "Optimise directory size only."}
        state, reason = ri.intent_state(fx.only(), r)
        self.assertEqual(state, "check")
        self.assertIn("targets", reason)

    def test_scoped_constructor_stop_with_surviving_product_does_not_reopen(self):
        fx = Fixture()
        r = self.settled(fx)
        fx.extra[STOP + ".2"] = "another scoped STOP"
        fx.text[STOP] = "verdict: STOP (scoped route), revised"
        self.assertEqual(ri.intent_state(fx.only(), r)[0], "settled")

    def test_abandonment_on_a_constructor_stop_reopens(self):
        fx = Fixture()
        r = self.settled(fx)
        fx.cards[DISC] = {**fx.cards[DISC], "status": "dropped"}
        self.assertEqual(ri.intent_state(fx.only(), r)[0], "check")

    def test_evidence_backed_reframing_extinguishes_pressure(self):
        fx = Fixture()
        fx.cards[GOLF] = {**fx.cards[GOLF], "question": "Target emission locality instead."}
        c = fx.only()
        blobs = fx.blobs()
        self.assertIn(STOP, blobs)
        r = receipt(c, "reframing", evidence=[STOP])
        self.assertEqual(ri.intent_state(c, r)[0], "settled")
        # A reframing must cite durable evidence; an unsupported claim does not settle.
        self.assertEqual(ri.intent_state(c, receipt(c, "reframing"))[0], "check")
        self.assertEqual(ri.intent_state(c, receipt(c, "reframing", evidence=[]))[0], "check")

    def test_product_obstruction_with_justified_defer_settles(self):
        fx = Fixture()
        self.settled(fx, "dormancy")
        self.settled(fx, "route-obstruction")

    def test_unrelated_easier_improvement_does_not_reopen(self):
        fx = Fixture()
        r = self.settled(fx)
        fx.cards[OTHER] = {**fx.cards[OTHER], "status": "done", "question": "Done quickly."}
        fx.extra["frontier/deltas/2026-12-03-easy-win.md"] = "claim: unrelated\nverdict: probe-pass"
        self.assertEqual(ri.intent_state(fx.only(), r)[0], "settled")

    def test_routine_negative_results_do_not_reopen(self):
        fx = Fixture()
        r = self.settled(fx)
        fx.text[DELTA] = "claim: golf\noutcome: done\nverdict: stop\nanother miss"
        fx.extra["frontier/deltas/2026-12-04-miss.md"] = "claim: golf\nverdict: stop"
        self.assertEqual(ri.intent_state(fx.only(), r)[0], "settled")

    def test_new_valuation_evidence_reopens(self):
        fx = Fixture()
        r = self.settled(fx)
        fx.extra["frontier/atlas/valuations/2026-12-05-price.md"] = "matched current price"
        state, reason = ri.intent_state(fx.only(), r)
        self.assertEqual(state, "check")
        self.assertIn("value", reason)

    def test_cosmetic_text_edits_do_not_reopen(self):
        fx = Fixture()
        r = self.settled(fx)
        fx.cards[GOLF] = {**fx.cards[GOLF], "question": "  construct PRODUCTS\n cheaply!! "}
        fx.cards[DISC] = {
            **fx.cards[DISC],
            "links": fx.cards[DISC]["links"] + ["frontier/deltas/2026-12-06-consolidation.md"],
        }
        fx.text[PURPOSE] = "# Programme\n\n**Purpose:** lower end-to-end decoder wall-time."
        self.assertEqual(ri.intent_state(fx.only(), r)[0], "settled")

    def test_material_purpose_change_reopens(self):
        fx = Fixture()
        r = self.settled(fx)
        fx.text[PURPOSE] = "# Programme\n\nPurpose: a general permutation library."
        state, reason = ri.intent_state(fx.only(), r)
        self.assertEqual((state, "purpose" in reason), ("check", True))


class StaleAndUnknownTests(unittest.TestCase):
    def test_missing_model_source_is_unknown_not_absent(self):
        fx = Fixture()
        del fx.text[MODEL]
        c = fx.only()
        self.assertIn(MODEL, c["missing"])
        state, reason = ri.intent_state(c, receipt(c, "aligned"))
        self.assertEqual(state, "check")
        self.assertIn(MODEL, reason)

    def test_outstanding_model_renewal_is_noted_not_a_verdict(self):
        c = Fixture().only()
        self.assertTrue(any("renewal" in n and "idea" in n for n in c["notes"]))

    def test_invalid_receipts_never_settle(self):
        c = Fixture().only()
        good = receipt(c, "aligned")
        for bad in (
            {**good, "evidence_fingerprint": "0" * 64},
            {**good, "evidence_fingerprint": "not-a-pin"},
            {**good, "topic": "f" * 24},
            {**good, "disposition": "fine"},
            {**good, "reason": "   "},
            {**good, "inputs": "garbage"},
            {k: v for k, v in good.items() if k != "kind"},
            "not a dict",
            None,
        ):
            self.assertEqual(ri.intent_state(c, bad)[0], "check", bad)

    def test_unknown_disposition_keeps_pressure(self):
        c = Fixture().only()
        state, reason = ri.intent_state(c, receipt(c, "unknown", remedy="Matched product price."))
        self.assertEqual(state, "finding")
        self.assertIn("Matched product price", reason)
        # A finding must name its smallest remedy.
        self.assertEqual(ri.intent_state(c, receipt(c, "unknown"))[0], "check")

    def test_owner_decision_is_visible_and_not_takeable(self):
        c = Fixture().only()
        r = receipt(c, "owner-decision", remedy="needs_louis on discovery: scope change")
        self.assertEqual(ri.intent_state(c, r)[0], "owner")


class DischargeTests(unittest.TestCase):
    def test_article_only_rewrite_cannot_discharge_drift(self):
        fx = Fixture()
        c = fx.only()
        r = receipt(c, "drift", remedy="Renew the matched valuation before narrowing the target.")
        self.assertEqual(ri.intent_state(c, r)[0], "finding")
        fx.text[POST] = f"Rewritten article citing {PURPOSE}."
        state, reason = ri.intent_state(fx.only(), r)
        self.assertEqual(state, "finding")
        self.assertIn("article-only", reason)

    def test_article_change_after_settlement_reopens(self):
        fx = Fixture()
        c = fx.only()
        r = receipt(c, "aligned")
        fx.text[POST] = f"New article citing {PURPOSE}."
        self.assertEqual(ri.intent_state(fx.only(), r)[0], "check")

    def test_research_change_after_drift_reopens_for_reassessment(self):
        fx = Fixture()
        c = fx.only()
        r = receipt(c, "drift", remedy="Restore the product target.")
        fx.cards[GOLF] = {**fx.cards[GOLF], "question": "Restore the product target."}
        self.assertEqual(ri.intent_state(fx.only(), r)[0], "check")

    def test_independent_disposition_extinguishes_drift(self):
        fx = Fixture()
        c = fx.only()
        self.assertEqual(ri.intent_state(c, receipt(c, "aligned"))[0], "settled")

    def test_assessment_receipt_does_not_self_trigger(self):
        fx = Fixture()
        c = fx.only()
        r = receipt(c, "aligned")
        # The assessment's own receipt, even if it carries an intent observation.
        fx.extra[f"frontier/editorial/{c['key']}.json"] = json.dumps(
            {**r, "research_intent": {"programmes": ["golf"], "observation": "self"}}
        )
        fx.extra["frontier/editorial/cccccccccccccccccccccccc.json"] = json.dumps(
            {
                **r,
                "topic": "cccccccccccccccccccccccc",
                "research_intent": {
                    "programmes": ["golf"],
                    "observation": "another intent receipt",
                },
            }
        )
        after = fx.only()
        self.assertEqual(after["evidence_fingerprint"], c["evidence_fingerprint"])
        self.assertEqual(ri.intent_state(after, r)[0], "settled")


class FailClosedTests(unittest.TestCase):
    def test_unreadable_card_text_fails_the_whole_projection(self):
        fx = Fixture()
        blobs = fx.blobs()

        def broken(path):
            if path == PURPOSE:
                raise OSError("object store unavailable")
            return fx.read(path)

        with self.assertRaises(OSError):
            ri.build(dict(fx.cards), blobs, broken, fx.posts(blobs))

    def test_fingerprint_is_deterministic(self):
        a, b = Fixture().only(), Fixture().only()
        self.assertEqual(a["evidence_fingerprint"], b["evidence_fingerprint"])
        self.assertEqual(a["legacy_fingerprint"], a["evidence_fingerprint"])


if __name__ == "__main__":
    unittest.main()
