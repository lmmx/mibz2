"""Editorial pressure is based on demonstrated and actively used research."""
import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "frontier" / "tools"))
import editorial_pressure as e


class EditorialTests(unittest.TestCase):
    def setUp(self):
        self.proof = "docs/notebook/result.md"
        self.delta = "frontier/deltas/result.md"
        self.post = "docs/site/blog/2026-11-01-post.md"
        self.blobs = {self.proof: "a", self.delta: "b", self.post: "c",
                      "docs/journal/use.md": "d", "frontier/tools/active.py": "e"}
        self.d = {self.delta: {"claim": "old", "outcome": "done",
                              "verdict": "diagnostic-pass", "evidence": self.proof}}

    def claim(self, cid="new", status="open"):
        return {"id": cid, "status": status, "premises": [self.proof]}

    def discover(self, claims, deltas=None, **kwargs):
        return e.discover(claims, self.d if deltas is None else deltas, self.blobs, **kwargs)

    def test_activity_and_demonstration_are_both_required(self):
        self.assertFalse(self.discover([self.claim(status="idea")]))
        self.assertFalse(self.discover([self.claim(status="done")]))
        self.assertFalse(self.discover([self.claim()], {}))
        self.assertFalse(self.discover([self.claim()], {self.delta: {
            **self.d[self.delta], "verdict": "stop"}}))
        self.assertEqual(len(self.discover([self.claim()])), 1)
        self.assertEqual(len(self.discover([self.claim(status="idea")], pending={"new"})), 1)

    def test_rename_and_duplicate_users_do_not_mint_topics(self):
        a = self.discover([self.claim()])
        b = self.discover([self.claim("another"), self.claim("third")])
        self.assertEqual(set(a), set(b))
        self.assertEqual(next(iter(b.values()))["users"], ["another", "third"])

    def test_missing_proof_is_not_positive_evidence(self):
        self.assertFalse(self.discover([self.claim()], {self.delta: {
            **self.d[self.delta], "evidence": "docs/missing.md"}}))

    def test_legacy_method_can_record_prior_use_and_current_activity(self):
        rec = {"finding": "Measured complementarity directs mathematical search",
               "kind": "discovery", "scope": "historical method, not future automation",
               "evidence": [self.proof], "use": ["docs/journal/use.md"],
               "activity": ["frontier/tools/active.py"]}
        c = {**self.claim(status="idea"), "public_findings": [rec]}
        self.assertEqual(len(self.discover([c], {})), 1)
        c["public_findings"] = [{**rec, "activity": [self.proof]}]
        self.assertFalse(self.discover([c], {}))

    def test_gap_only_after_semantic_disposition(self):
        c = next(iter(self.discover([self.claim()]).values()))
        posts = {self.post: "c"}
        self.assertEqual(e.coverage_state(c, None, posts, "tree", [])[0], "check")
        r = {"topic": c["key"], "evidence_fingerprint": c["evidence_fingerprint"],
             "disposition": "gap", "blog_tree": "tree", "reason": "distinct finding absent"}
        self.assertEqual(e.coverage_state(c, r, posts, "tree", [])[0], "gap")
        self.assertEqual(e.coverage_state(c, r, posts, "new-tree", [])[0], "check")
        self.assertEqual(e.coverage_state({**c, "evidence_fingerprint": "new"}, r,
                                          posts, "tree", [])[0], "check")

    def test_covered_is_specific_to_post_content_not_unrelated_posts(self):
        c = next(iter(self.discover([self.claim()]).values()))
        r = {"topic": c["key"], "evidence_fingerprint": c["evidence_fingerprint"],
             "disposition": "covered", "posts": {self.post: "c"}, "reason": "section explains it"}
        self.assertEqual(e.coverage_state(c, r, {self.post: "c"}, "new-tree", [])[0], "settled")
        self.assertEqual(e.coverage_state(c, r, {self.post: "new"}, "new-tree", [])[0], "check")

    def test_existing_card_suppresses_duplicate_work_not_published_or_dropped(self):
        c = next(iter(self.discover([self.claim()]).values()))
        card = {"id": "draft", "status": "open", "stage": "draft", "editorial_topics": [c["key"]]}
        self.assertEqual(e.coverage_state(c, None, {}, "tree", [card])[0], "in-progress")
        self.assertEqual(e.coverage_state(c, None, {}, "tree", [{**card, "status": "dropped"}])[0], "check")
        self.assertEqual(e.coverage_state(c, None, {}, "tree", [{**card, "stage": "published"}])[0], "check")

    def test_partial_coverage_attracts_update_not_duplicate_article(self):
        c = next(iter(self.discover([self.claim()]).values()))
        r = {"topic": c["key"], "evidence_fingerprint": c["evidence_fingerprint"],
             "disposition": "update", "posts": {self.post: "c"}, "blog_tree": "tree",
             "reason": "method covered but new measured application missing"}
        self.assertEqual(e.coverage_state(c, r, {self.post: "c"}, "tree", [])[0], "update")


    def test_every_new_delta_needs_a_mark_even_without_verdict(self):
        old = {"frontier/deltas/old.md": "same", "frontier/deltas/changed.md": "old"}
        blobs = {**old, "frontier/deltas/changed.md": "new",
                 "frontier/deltas/new.md": "new", "frontier/deltas/README.md": "new"}
        paths = e.new_work(blobs, old)
        self.assertEqual(paths, ["frontier/deltas/changed.md", "frontier/deltas/new.md"])
        items = e.mine_work({}, paths, {p: {"outcome": "done"} for p in paths}, blobs)
        self.assertEqual(len(items), 2)
        self.assertTrue(all(e.coverage_state(c, None, {}, "tree", [])[0] == "check"
                            for c in items.values()))

    def test_positive_and_mining_same_work_item_are_one_obligation(self):
        items = self.discover([self.claim()])
        e.mine_work(items, [self.delta], self.d, self.blobs)
        self.assertEqual(len(items), 1)
        self.assertTrue(items[e.work_key(self.delta)]["mining"])

    def test_pending_expiry_and_completion(self):
        c = next(iter(self.discover([self.claim()]).values()))
        lease = {"holder": "a", "instance": "1234", "expires": "then", "released": False}
        def state(receipt=None, **kwargs):
            return e.assessment_state(c, receipt, {}, "tree", [], lease=lease, **kwargs)[0]
        self.assertEqual(state(live=True), "pending")
        self.assertEqual(state(live=False), "recover")
        self.assertEqual(state(live=False, handoffs=[{"number": 4, "head": {"sha": "a"*40}}]), "handoff")
        mark = {"topic": c["key"], "evidence_fingerprint": c["evidence_fingerprint"],
                "disposition": "not-news", "reason": "a scoped null"}
        self.assertEqual(state(mark, live=False), "settled")
        self.assertEqual(state({**mark, "evidence_fingerprint": "changed"}, live=False), "recover")

    def test_board_card_does_not_mark_unmined_work(self):
        c = next(iter(self.discover([self.claim()]).values()))
        cards = [{"id": "draft", "status": "open", "stage": "draft", "editorial_topics": [c["key"]]}]
        self.assertEqual(e.assessment_state(c, None, {}, "tree", cards)[0], "check")
        incomplete = {"topic": c["key"], "evidence_fingerprint": c["evidence_fingerprint"],
                      "reason": "not a completed assessment"}
        self.assertEqual(e.assessment_state(c, incomplete, {}, "tree", cards)[0], "check")
        gap = {**incomplete, "disposition": "gap", "blog_tree": "tree"}
        self.assertEqual(e.assessment_state(c, gap, {}, "tree", cards)[0], "in-progress")
        self.assertEqual(e.assessment_state(c, gap, {}, "changed-tree", cards)[0], "check")

    def test_topic_and_receipt_branch_are_deterministic(self):
        key = e.work_key(self.delta)
        self.assertEqual(e.lease_id(key), "editorial-" + key)
        self.assertEqual(e.receipt_path(key), "frontier/editorial/" + key + ".json")
        with self.assertRaises(ValueError):
            e.lease_id("../bad")


    def test_routine_mining_deferral_preserves_findings_ownership_and_receipts(self):
        from types import SimpleNamespace
        f = SimpleNamespace(live=lambda lease: lease.get("live", False))
        candidates = e.mine_work({}, [self.delta], self.d, self.blobs)
        key = e.work_key(self.delta)
        candidate = candidates[key]
        snap = {"candidates": candidates, "receipts": {}, "posts": {},
                "blog_tree": "tree", "cards": [], "routine_mining": False}

        def state(holds=None, prs=None):
            return e.available(f, key, snap, holds or {}, prs or [])[1]

        self.assertEqual(state(), "deferred")
        self.assertEqual(state({e.lease_id(key): ("a", {
            "holder": "old", "released": False, "live": False})}), "deferred")
        self.assertEqual(state({e.lease_id(key): ("a", {
            "holder": "old", "released": False, "live": True})}), "pending")
        self.assertEqual(state(prs=[{"number": 1, "head": {
            "ref": e.branch_prefix(key) + "handoff", "sha": "a"*40}}]), "handoff")
        snap["receipts"][key] = {"topic": key,
            "evidence_fingerprint": candidate["evidence_fingerprint"],
            "reason": "not positive", "disposition": "not-news"}
        self.assertEqual(state(), "settled")
        snap["receipts"][key] = {**snap["receipts"][key], "disposition": "gap",
                                 "blog_tree": "old-tree"}
        self.assertEqual(state(), "check")
        snap["receipts"].clear()
        snap["candidates"] = self.discover([self.claim()])
        self.assertEqual(state(), "check")
        snap["candidates"] = candidates
        snap["routine_mining"] = True
        self.assertEqual(state(), "check")

    def test_routine_mining_deferral_refuses_new_acquisition(self):
        from unittest import mock
        from types import SimpleNamespace
        f = SimpleNamespace(rest_state=lambda: ("open", None, ""),
                            admission_snapshot=lambda: "epoch",
                            holds=lambda **kwargs: {},
                            read_open_prs=lambda: ([], None),
                            live=lambda lease: False)
        key = e.work_key(self.delta)
        snap = {"candidates": e.mine_work({}, [self.delta], self.d, self.blobs),
                "receipts": {}, "posts": {}, "blog_tree": "tree", "cards": [],
                "routine_mining": False}
        with (mock.patch.object(e, "read_snapshot", return_value=snap),
              mock.patch.object(e, "exact_hold", return_value=(None, None))):
            with self.assertRaisesRegex(ValueError, "deferred:"):
                e.acquire(f, key, "test")


class ReservationTests(unittest.TestCase):
    """The real shared hold and admission CAS, two independent clones, no GitHub."""

    def test_atomic_acquisition_expiry_and_old_owner_fenced(self):
        import tempfile
        from unittest import mock
        import test_frontier as tf
        import datetime as dt
        import threading
        with tempfile.TemporaryDirectory() as temp:
            sb = tf.FrontierSandbox(pathlib.Path(temp))
            a, b = [tf._load_frontier_module(sb.clone(n)) for n in ("editor-a", "editor-b")]
            key = e.work_key("frontier/deltas/new.md")
            cid = e.lease_id(key)
            candidate = {"key": key, "evidence_fingerprint": "f"*64, "sources": ["docs/premise.md"]}
            def snap(f, *_args):
                return {"pin": f.git("rev-parse", "origin/master")[1], "blog_tree": "t",
                        "candidates": {key: candidate}, "receipts": {}, "posts": {}, "cards": []}
            barrier = threading.Barrier(2)
            results = []
            def take(f, who):
                with mock.patch.object(f, "read_open_prs", return_value=([], None)):
                    barrier.wait()
                    try:
                        results.append((f, e.acquire(f, key, who)))
                    except (ValueError, SystemExit):
                        pass
            with mock.patch.object(e, "read_snapshot", side_effect=snap):
                threads = [threading.Thread(target=take, args=(f, who))
                           for f, who in ((a, "editor-a"), (b, "editor-b"))]
                for t in threads:
                    t.start()
                for t in threads:
                    t.join()
                self.assertEqual(len(results), 1)
                winner, lease = results[0]
                loser = b if winner is a else a
                # Losing checkout cannot use the public token while the hold is live.
                with self.assertRaises(SystemExit):
                    loser.mine(cid, lease["session"])
                # Simulate an abandoned reservation passing its bounded expiry.
                future = winner.now() + dt.timedelta(minutes=e.LEASE_MINUTES + 1)
                with (mock.patch.object(loser, "now", return_value=future),
                      mock.patch.object(loser, "read_open_prs", return_value=([], None))):
                    recovered = e.acquire(loser, key, "successor")
                self.assertNotEqual(recovered["session"], lease["session"])
                self.assertNotEqual(recovered["instance"], lease["instance"])
                with self.assertRaises(SystemExit):
                    winner.mine(cid, lease["session"])


if __name__ == "__main__":
    unittest.main()
