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

    def test_methodology_in_use_needs_no_positive_outcome_but_needs_sources(self):
        rec = {"finding": "Separate exact construction from consumer valuation",
               "kind": "methodology", "scope": "method in use; outcome uncertain",
               "evidence": [self.proof], "use": ["docs/journal/use.md"],
               "activity": ["frontier/tools/active.py"]}
        c = {**self.claim(), "public_findings": [rec]}
        negative = {self.delta: {**self.d[self.delta], "verdict": "stop"}}
        candidates = self.discover([c], negative)
        self.assertEqual(len(candidates), 1)
        candidate = next(iter(candidates.values()))
        self.assertEqual(candidate["kind"], "methodology")
        self.assertEqual(e.coverage_state(candidate, None, {}, "tree", [])[0], "check")
        c["public_findings"] = [{**rec, "use": []}]
        self.assertFalse(self.discover([c], negative))
        c["public_findings"] = [{**rec, "use": ["docs/missing.md"]}]
        self.assertFalse(self.discover([c], negative))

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



class RelevantEvidenceTests(unittest.TestCase):
    """#2220 replay: shared-file churn must not re-attract; material change must."""

    def setUp(self):
        import hashlib, json
        self.h = lambda s: hashlib.sha1(s.encode()).hexdigest()
        self.delta = "frontier/deltas/2026-11-30-atlas-sparse-limits.md"
        self.prod = "frontier/atlas/products/2026-11-30-sparse-limits.md"
        self.cat = "frontier/atlas/catalog.json"
        self.dec = "docs/journal/decisions.md"
        self.dead = "frontier/dead-ends.tsv"
        self.tool = "frontier/tools/frontier.py"
        self.catalog = {"schema": 1, "targets": [], "families": [
            {"id": "own", "source": {"path": self.prod}, "note": "obstruction"},
            {"id": "other", "source": {"path": "frontier/atlas/products/other.md"}}]}
        self.files = {
            self.delta: "claim: atlas\n", self.prod: "result\n",
            self.cat: json.dumps(self.catalog),
            self.dec: "# Decisions\n\n## 1 Dec: atlas\nsee 2026-11-30-atlas-sparse-limits\n",
            self.dead: "claim\tverdict\nfused\tSTOP\natlas\tSTOP scoped\n",
            self.tool: "code\n",
        }
        self.dumps = json.dumps

    def fp(self, sources, kind="mining", users=("atlas",), files=None):
        files = files or self.files
        c = {"key": "a" * 24, "sources": sorted(sources), "kind": kind, "users": list(users)}
        blobs = {p: self.h(v) for p, v in files.items()}
        e.refine_fingerprints({"k": c}, blobs, files.__getitem__)
        return c

    def changed(self, **edits):
        return {**self.files, **edits}

    def test_unrelated_catalog_entry_does_not_invalidate_but_own_entry_does(self):
        src = [self.delta, self.prod, self.cat]
        base = self.fp(src)["evidence_fingerprint"]
        grown = {**self.catalog, "families": self.catalog["families"] + [{"id": "new", "source": {"path": "x"}}]}
        self.assertEqual(self.fp(src, files=self.changed(**{self.cat: self.dumps(grown)}))["evidence_fingerprint"], base)
        own = {**self.catalog, "families": [{**self.catalog["families"][0], "note": "revised"},
                                            self.catalog["families"][1]]}
        self.assertNotEqual(self.fp(src, files=self.changed(**{self.cat: self.dumps(own)}))["evidence_fingerprint"], base)
        self.assertNotEqual(self.fp(src, files=self.changed(**{self.cat: "{not json"}))["evidence_fingerprint"], base)

    def test_unmatched_shared_file_fails_closed_to_whole_blob(self):
        src = [self.delta, self.cat]  # no catalog entry names this work
        base = self.fp(src, users=())
        grown = {**self.catalog, "families": self.catalog["families"] + [{"id": "new"}]}
        after = self.fp(src, users=(), files=self.changed(**{self.cat: self.dumps(grown)}))
        self.assertNotEqual(after["evidence_fingerprint"], base["evidence_fingerprint"])

    def test_append_only_ledgers_scope_to_naming_rows_and_sections(self):
        src = [self.delta, self.dec, self.dead]
        base = self.fp(src)["evidence_fingerprint"]
        files = self.changed(**{self.dec: self.files[self.dec] + "\n## 2 Dec: unrelated\nother\n",
                                self.dead: self.files[self.dead] + "other\tKILL\n"})
        self.assertEqual(self.fp(src, files=files)["evidence_fingerprint"], base)
        named = self.changed(**{self.dec: self.files[self.dec] + "\n## 2 Dec\n2026-11-30-atlas-sparse-limits revisited\n"})
        self.assertNotEqual(self.fp(src, files=named)["evidence_fingerprint"], base)
        row = self.changed(**{self.dead: self.files[self.dead] + "atlas\tREFUTED\n"})
        self.assertNotEqual(self.fp(src, files=row)["evidence_fingerprint"], base)

    def test_shared_tool_code_is_context_for_mining_not_for_positive_results(self):
        src = [self.delta, self.tool]
        files = self.changed(**{self.tool: "changed by later work\n"})
        self.assertEqual(self.fp(src)["evidence_fingerprint"], self.fp(src, files=files)["evidence_fingerprint"])
        self.assertNotEqual(self.fp(src, "review")["evidence_fingerprint"],
                            self.fp(src, "review", files=files)["evidence_fingerprint"])

    def test_dedicated_evidence_and_delta_changes_still_invalidate(self):
        src = [self.delta, self.prod, self.cat, self.tool]
        base = self.fp(src)["evidence_fingerprint"]
        self.assertNotEqual(self.fp(src, files=self.changed(**{self.prod: "renewed registration\n"}))["evidence_fingerprint"], base)
        self.assertNotEqual(self.fp(src, files=self.changed(**{self.delta: "amended\n"}))["evidence_fingerprint"], base)

    def test_without_shared_sources_the_identity_is_the_legacy_one(self):
        c = self.fp([self.delta, self.prod])
        self.assertEqual(c["evidence_fingerprint"], c["legacy_fingerprint"])

    def _f(self, then_files, *, log_rc=0):
        from types import SimpleNamespace
        commit = "c" * 40
        def git(*args):
            if args[0] == "log":
                return log_rc, commit
            if args[0] == "ls-tree":
                ref = args[3]
                if ref != commit:
                    return 1, ""
                paths = args[5:]
                return 0, "\n".join(f"100644 blob {self.h(then_files[p])}\t{p}" for p in paths if p in then_files)
            if args[0] == "show":
                ref, path = args[1].split(":", 1)
                return (0, then_files[path]) if path in then_files else (1, "")
            return 1, ""
        return SimpleNamespace(git=git)

    def test_migration_accepts_only_proven_equal_relevant_evidence(self):
        src = [self.delta, self.prod, self.cat]
        old = self.files
        grown = {**self.catalog, "families": self.catalog["families"] + [{"id": "new"}]}
        now = self.changed(**{self.cat: self.dumps(grown)})
        cand = self.fp(src, files=now)
        legacy_old = e.digest({p: self.h(old[p]) for p in src})
        receipt = {"topic": cand["key"], "evidence_fingerprint": legacy_old,
                   "disposition": "not-news", "reason": "scoped null"}
        self.assertFalse(e.valid_receipt(cand, receipt))
        migrated = e.migrate_receipt(self._f(old), "p" * 40, cand, receipt)
        self.assertTrue(e.valid_receipt(cand, migrated))
        self.assertEqual(migrated["migrated_from"], legacy_old)
        # Own entry changed since the receipt: remains invalid (material).
        own = {**self.catalog, "families": [{**self.catalog["families"][0], "note": "revised"}]}
        cand2 = self.fp(src, files=self.changed(**{self.cat: self.dumps(own)}))
        self.assertFalse(e.valid_receipt(cand2, e.migrate_receipt(self._f(old), "p" * 40, cand2, receipt)))
        # Unreconstructable history or unreadable git: never falsely settled.
        wrong = {**receipt, "evidence_fingerprint": "0" * 64}
        self.assertFalse(e.valid_receipt(cand, e.migrate_receipt(self._f(old), "p" * 40, cand, wrong)))
        self.assertFalse(e.valid_receipt(cand, e.migrate_receipt(self._f(old, log_rc=1), "p" * 40, cand, receipt)))
        # A receipt naming the current legacy identity is unchanged evidence.
        same = {**receipt, "evidence_fingerprint": cand["legacy_fingerprint"]}
        self.assertTrue(e.valid_receipt(cand, e.migrate_receipt(self._f({}), "p" * 40, cand, same)))


class AdministrativeDemandTests(unittest.TestCase):
    def test_editorial_records_do_not_attract_their_own_mining(self):
        blobs = {"frontier/deltas/a.md": "1", "frontier/deltas/b.md": "2", "frontier/deltas/c.md": "3",
                 "frontier/editorial/" + "a" * 24 + ".json": "4", "docs/site/blog/2026-11-01-p.md": "5",
                 "docs/notebook/r.md": "6"}
        deltas = {"frontier/deltas/a.md": {"claim": "none", "evidence": "frontier/editorial/" + "a" * 24 + ".json"},
                  "frontier/deltas/b.md": {"claim": "card", "evidence": "docs/site/blog/2026-11-01-p.md"},
                  "frontier/deltas/c.md": {"claim": "research", "evidence": "docs/site/blog/2026-11-01-p.md docs/notebook/r.md"}}
        got = e.mine_work({}, sorted(deltas), deltas, blobs, [{"id": "card"}])
        self.assertEqual([c["finding"] for c in got.values()], ["Unmined research contribution: c.md"])

    def test_duplicate_integration_receipts_collapse_2187_2188(self):
        head, squash, other = "38e3101149a4525b9fc246a9b4d957c6789c5db1", "9d40883dab19fc530d3272198ad440ebd21844a1", "dba0e839998a53f6d8481d4ad0a11faf219d133b"
        a = {"claim": "none", "outcome": "done", "evidence":
             f"PR #2139 (exact head {head}, squash {squash}); PR #2134 (audited at {other}, not merged)"}
        b = {"claim": "none", "outcome": "done", "evidence":
             f"PR #2139 (head {head}, squash {squash}); PR #2134 (head {other}, review comment #7333799200)"}
        self.assertEqual(e.receipt_identity(a), e.receipt_identity(b))
        paths = ["frontier/deltas/2026-12-02-buzzsaw-journal-review-integration.md",
                 "frontier/deltas/2026-12-02-buzzsaw-transcript-integration.md"]
        blobs = {p: str(i) for i, p in enumerate(paths)}
        got = e.mine_work({}, paths, dict(zip(paths, (b, a))), blobs)
        self.assertEqual(len(got), 1)
        only = next(iter(got.values()))
        self.assertEqual(only["sources"], sorted(paths))
        self.assertEqual(only["duplicates"], [paths[1]])
        # A different exact head, outcome or any non-PR evidence keeps distinct records.
        self.assertNotEqual(e.receipt_identity({**a, "evidence": a["evidence"].replace(head, "f" * 40)}),
                            e.receipt_identity(b))
        self.assertNotEqual(e.receipt_identity({**a, "outcome": "partial"}), e.receipt_identity(b))
        self.assertIsNone(e.receipt_identity({**a, "evidence": a["evidence"] + "; docs/notebook/r.md"}))
        self.assertIsNone(e.receipt_identity({"evidence": "docs/notebook/r.md"}))

    def test_batch_is_bounded_and_skips_without_redoing(self):
        from unittest import mock
        import datetime as dt
        from types import SimpleNamespace
        t0 = dt.datetime(2026, 12, 2, 12, tzinfo=dt.timezone.utc)
        f = SimpleNamespace(now=lambda: t0)
        keys = [f"{i:024x}" for i in range(9)]
        with self.assertRaises(ValueError):
            e.acquire_batch(f, keys, "a")
        calls = []
        def fake(f, key, by, *, session, deadline, blog_tree, batch):
            calls.append((key, session, deadline, blog_tree))
            self.assertEqual(batch, keys[0])
            if key == keys[1]:
                raise ValueError("acquisition lost or refused; refresh and choose other work: lost")
            if key == keys[2]:
                raise ValueError("settled: already assessed")
            if key == keys[4]:
                raise ValueError("live hold capacity reached")
            return {"topic": key, "expires": (t0 + dt.timedelta(minutes=30)).isoformat(),
                    "blog_tree": "tree", "session": session}
        with mock.patch.object(e, "acquire", side_effect=fake):
            leases, skipped = e.acquire_batch(f, keys[:6], "a")
        self.assertEqual([l["topic"] for l in leases], [keys[0], keys[3]])
        self.assertEqual([k for k, _ in skipped], [keys[1], keys[2], keys[4]])  # global stop at 4
        self.assertEqual(len({c[1] for c in calls}), 1)
        self.assertEqual({c[2] for c in calls}, {t0 + dt.timedelta(minutes=e.LEASE_MINUTES)})
        self.assertEqual([c[3] for c in calls], [None, "tree", "tree", "tree", "tree"])

    def test_review_findings_batch_handoff_systemexit_mixed_evidence_heading(self):
        from unittest import mock
        import datetime as dt
        from types import SimpleNamespace
        # (1) The batch PR branch is a handoff for every member, not only the first.
        k1, k2 = "1" * 24, "2" * 24
        c = {"key": k2, "evidence_fingerprint": "f", "sources": [], "kind": "review"}
        snap = {"candidates": {k2: c}, "receipts": {}, "posts": {}, "blog_tree": "t", "cards": []}
        lease = {"topic": k2, "batch": k1, "session": "s", "released": False, "holder": "a",
                 "instance": "i", "expires": "then"}
        f = SimpleNamespace(live=lambda lease: False)
        pr = {"number": 9, "head": {"ref": e.branch_prefix(k1) + "s", "sha": "a" * 40}}
        holds = {e.lease_id(k2): ("x", lease)}
        self.assertEqual(e.available(f, k2, snap, holds, [pr])[1], "handoff")
        other = {"number": 9, "head": {"ref": e.branch_prefix(k1) + "other", "sha": "a" * 40}}
        self.assertEqual(e.available(f, k2, snap, holds, [other])[1], "recover")
        # (2) A transient SystemExit mid-batch stops and still reports what is held.
        t0 = dt.datetime(2026, 12, 2, tzinfo=dt.timezone.utc)
        g = SimpleNamespace(now=lambda: t0)
        def fake(f, key, by, **kw):
            if key == k2:
                raise SystemExit("holds unavailable")
            return {"topic": key, "blog_tree": "t", "session": kw["session"]}
        with mock.patch.object(e, "acquire", side_effect=fake):
            leases, skipped = e.acquire_batch(g, [k1, k2, "3" * 24], "a")
        self.assertEqual([l["topic"] for l in leases], [k1])
        self.assertEqual([k for k, _ in skipped], [k2])
        # (4) Research evidence beside a post keeps an unclaimed delta mined.
        self.assertFalse(e.editorial_record({"claim": "none"}, ["bench/new.txt", "docs/site/blog/p.md"]))
        self.assertTrue(e.editorial_record({"claim": "none"}, ["docs/site/blog/p.md", "frontier/deltas/x.md"]))
        # (5) A '#123' line is not a heading: a reversal inside a named section invalidates.
        before = "# D\n\n## 1 Dec: foo-claim\n#2100 merged.\nVerdict: ADOPT\n"
        after = before.replace("ADOPT", "REVERTED")
        self.assertNotEqual(e.scoped_value("docs/journal/decisions.md", before, ["foo-claim"]),
                            e.scoped_value("docs/journal/decisions.md", after, ["foo-claim"]))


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

    def test_batch_cas_per_target_loser_skips_holder_keeps(self):
        import tempfile
        from unittest import mock
        import test_frontier as tf
        with tempfile.TemporaryDirectory() as temp:
            sb = tf.FrontierSandbox(pathlib.Path(temp))
            a, b = [tf._load_frontier_module(sb.clone(n)) for n in ("batch-a", "batch-b")]
            keys = [e.work_key(f"frontier/deltas/{n}.md") for n in ("x", "y", "z")]
            cands = {k: {"key": k, "evidence_fingerprint": "f" * 64, "sources": ["docs/premise.md"]}
                     for k in keys}
            def snap(f, *_args):
                return {"pin": f.git("rev-parse", "origin/master")[1], "blog_tree": "t",
                        "candidates": cands, "receipts": {}, "posts": {}, "cards": []}
            with (mock.patch.object(e, "read_snapshot", side_effect=snap),
                  mock.patch.object(a, "read_open_prs", return_value=([], None)),
                  mock.patch.object(b, "read_open_prs", return_value=([], None))):
                other = e.acquire(b, keys[1], "batch-b")
                leases, skipped = e.acquire_batch(a, keys, "batch-a")
            self.assertEqual([l["topic"] for l in leases], [keys[0], keys[2]])
            self.assertEqual([k for k, _ in skipped], [keys[1]])
            self.assertEqual(len({l["session"] for l in leases}), 1)
            self.assertEqual(len({l["expires"] for l in leases}), 1)
            for l in leases:
                a.mine(e.lease_id(l["topic"]), l["session"])
            b.mine(e.lease_id(keys[1]), other["session"])


if __name__ == "__main__":
    unittest.main()
