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


if __name__ == "__main__":
    unittest.main()
