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
        self.blobs = {
            self.proof: "a",
            self.delta: "b",
            self.post: "c",
            "docs/journal/use.md": "d",
            "frontier/tools/active.py": "e",
        }
        self.d = {
            self.delta: {
                "claim": "old",
                "outcome": "done",
                "verdict": "diagnostic-pass",
                "evidence": self.proof,
            }
        }

    def claim(self, cid="new", status="open"):
        return {"id": cid, "status": status, "premises": [self.proof]}

    def discover(self, claims, deltas=None, **kwargs):
        return e.discover(claims, self.d if deltas is None else deltas, self.blobs, **kwargs)

    def test_activity_and_demonstration_are_both_required(self):
        self.assertFalse(self.discover([self.claim(status="idea")]))
        self.assertFalse(self.discover([self.claim(status="done")]))
        self.assertFalse(self.discover([self.claim()], {}))
        self.assertFalse(
            self.discover([self.claim()], {self.delta: {**self.d[self.delta], "verdict": "stop"}})
        )
        self.assertEqual(len(self.discover([self.claim()])), 1)
        self.assertEqual(len(self.discover([self.claim(status="idea")], pending={"new"})), 1)

    def test_rename_and_duplicate_users_do_not_mint_topics(self):
        a = self.discover([self.claim()])
        b = self.discover([self.claim("another"), self.claim("third")])
        self.assertEqual(set(a), set(b))
        self.assertEqual(next(iter(b.values()))["users"], ["another", "third"])

    def test_missing_proof_is_not_positive_evidence(self):
        self.assertFalse(
            self.discover(
                [self.claim()], {self.delta: {**self.d[self.delta], "evidence": "docs/missing.md"}}
            )
        )

    def test_legacy_method_can_record_prior_use_and_current_activity(self):
        rec = {
            "finding": "Measured complementarity directs mathematical search",
            "kind": "discovery",
            "scope": "historical method, not future automation",
            "evidence": [self.proof],
            "use": ["docs/journal/use.md"],
            "activity": ["frontier/tools/active.py"],
        }
        c = {**self.claim(status="idea"), "public_findings": [rec]}
        self.assertEqual(len(self.discover([c], {})), 1)
        c["public_findings"] = [{**rec, "activity": [self.proof]}]
        self.assertFalse(self.discover([c], {}))

    def test_methodology_in_use_needs_no_positive_outcome_but_needs_sources(self):
        rec = {
            "finding": "Separate exact construction from consumer valuation",
            "kind": "methodology",
            "scope": "method in use; outcome uncertain",
            "evidence": [self.proof],
            "use": ["docs/journal/use.md"],
            "activity": ["frontier/tools/active.py"],
        }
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
        r = {
            "topic": c["key"],
            "evidence_fingerprint": c["evidence_fingerprint"],
            "disposition": "gap",
            "blog_tree": "tree",
            "reason": "distinct finding absent",
        }
        self.assertEqual(e.coverage_state(c, r, posts, "tree", [])[0], "gap")
        self.assertEqual(e.coverage_state(c, r, posts, "new-tree", [])[0], "check")
        self.assertEqual(
            e.coverage_state({**c, "evidence_fingerprint": "new"}, r, posts, "tree", [])[0], "check"
        )

    def test_covered_is_specific_to_post_content_not_unrelated_posts(self):
        c = next(iter(self.discover([self.claim()]).values()))
        r = {
            "topic": c["key"],
            "evidence_fingerprint": c["evidence_fingerprint"],
            "disposition": "covered",
            "posts": {self.post: "c"},
            "reason": "section explains it",
        }
        self.assertEqual(e.coverage_state(c, r, {self.post: "c"}, "new-tree", [])[0], "settled")
        self.assertEqual(e.coverage_state(c, r, {self.post: "new"}, "new-tree", [])[0], "check")

    def test_existing_card_suppresses_duplicate_work_not_published_or_dropped(self):
        c = next(iter(self.discover([self.claim()]).values()))
        card = {"id": "draft", "status": "open", "stage": "draft", "editorial_topics": [c["key"]]}
        self.assertEqual(e.coverage_state(c, None, {}, "tree", [card])[0], "in-progress")
        self.assertEqual(
            e.coverage_state(c, None, {}, "tree", [{**card, "status": "dropped"}])[0], "check"
        )
        self.assertEqual(
            e.coverage_state(c, None, {}, "tree", [{**card, "stage": "published"}])[0], "check"
        )

    def test_partial_coverage_attracts_update_not_duplicate_article(self):
        c = next(iter(self.discover([self.claim()]).values()))
        r = {
            "topic": c["key"],
            "evidence_fingerprint": c["evidence_fingerprint"],
            "disposition": "update",
            "posts": {self.post: "c"},
            "blog_tree": "tree",
            "reason": "method covered but new measured application missing",
        }
        self.assertEqual(e.coverage_state(c, r, {self.post: "c"}, "tree", [])[0], "update")

    def test_every_new_delta_needs_a_mark_even_without_verdict(self):
        old = {"frontier/deltas/old.md": "same", "frontier/deltas/changed.md": "old"}
        blobs = {
            **old,
            "frontier/deltas/changed.md": "new",
            "frontier/deltas/new.md": "new",
            "frontier/deltas/README.md": "new",
        }
        paths = e.new_work(blobs, old)
        self.assertEqual(paths, ["frontier/deltas/changed.md", "frontier/deltas/new.md"])
        items = e.mine_work({}, paths, {p: {"outcome": "done"} for p in paths}, blobs)
        self.assertEqual(len(items), 2)
        self.assertTrue(
            all(e.coverage_state(c, None, {}, "tree", [])[0] == "check" for c in items.values())
        )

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
        self.assertEqual(
            state(live=False, handoffs=[{"number": 4, "head": {"sha": "a" * 40}}]), "handoff"
        )
        mark = {
            "topic": c["key"],
            "evidence_fingerprint": c["evidence_fingerprint"],
            "disposition": "not-news",
            "reason": "a scoped null",
        }
        self.assertEqual(state(mark, live=False), "settled")
        self.assertEqual(state({**mark, "evidence_fingerprint": "changed"}, live=False), "recover")

    def test_board_card_does_not_mark_unmined_work(self):
        c = next(iter(self.discover([self.claim()]).values()))
        cards = [
            {"id": "draft", "status": "open", "stage": "draft", "editorial_topics": [c["key"]]}
        ]
        self.assertEqual(e.assessment_state(c, None, {}, "tree", cards)[0], "check")
        incomplete = {
            "topic": c["key"],
            "evidence_fingerprint": c["evidence_fingerprint"],
            "reason": "not a completed assessment",
        }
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
        snap = {
            "candidates": candidates,
            "receipts": {},
            "posts": {},
            "blog_tree": "tree",
            "cards": [],
            "routine_mining": False,
        }

        def state(holds=None, prs=None):
            return e.available(f, key, snap, holds or {}, prs or [])[1]

        self.assertEqual(state(), "deferred")
        self.assertEqual(
            state({e.lease_id(key): ("a", {"holder": "old", "released": False, "live": False})}),
            "deferred",
        )
        self.assertEqual(
            state({e.lease_id(key): ("a", {"holder": "old", "released": False, "live": True})}),
            "pending",
        )
        self.assertEqual(
            state(
                prs=[
                    {
                        "number": 1,
                        "head": {"ref": e.branch_prefix(key) + "handoff", "sha": "a" * 40},
                    }
                ]
            ),
            "handoff",
        )
        snap["receipts"][key] = {
            "topic": key,
            "evidence_fingerprint": candidate["evidence_fingerprint"],
            "reason": "not positive",
            "disposition": "not-news",
        }
        self.assertEqual(state(), "settled")
        snap["receipts"][key] = {
            **snap["receipts"][key],
            "disposition": "gap",
            "blog_tree": "old-tree",
        }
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

        f = SimpleNamespace(
            rest_state=lambda: ("open", None, ""),
            admission_snapshot=lambda: "epoch",
            holds=lambda **kwargs: {},
            read_open_prs=lambda: ([], None),
            live=lambda lease: False,
        )
        key = e.work_key(self.delta)
        snap = {
            "candidates": e.mine_work({}, [self.delta], self.d, self.blobs),
            "receipts": {},
            "posts": {},
            "blog_tree": "tree",
            "cards": [],
            "routine_mining": False,
        }
        with (
            mock.patch.object(e, "read_snapshot", return_value=snap),
            mock.patch.object(e, "exact_hold", return_value=(None, None)),
        ):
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
        self.catalog = {
            "schema": 1,
            "targets": [],
            "families": [
                {"id": "own", "source": {"path": self.prod}, "note": "obstruction"},
                {"id": "other", "source": {"path": "frontier/atlas/products/other.md"}},
            ],
        }
        self.files = {
            self.delta: "claim: atlas\n",
            self.prod: "result\n",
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
        grown = {
            **self.catalog,
            "families": self.catalog["families"] + [{"id": "new", "source": {"path": "x"}}],
        }
        self.assertEqual(
            self.fp(src, files=self.changed(**{self.cat: self.dumps(grown)}))[
                "evidence_fingerprint"
            ],
            base,
        )
        own = {
            **self.catalog,
            "families": [
                {**self.catalog["families"][0], "note": "revised"},
                self.catalog["families"][1],
            ],
        }
        self.assertNotEqual(
            self.fp(src, files=self.changed(**{self.cat: self.dumps(own)}))["evidence_fingerprint"],
            base,
        )
        self.assertNotEqual(
            self.fp(src, files=self.changed(**{self.cat: "{not json"}))["evidence_fingerprint"],
            base,
        )

    def test_unmatched_shared_file_fails_closed_to_whole_blob(self):
        src = [self.delta, self.cat]  # no catalog entry names this work
        base = self.fp(src, users=())
        grown = {**self.catalog, "families": self.catalog["families"] + [{"id": "new"}]}
        after = self.fp(src, users=(), files=self.changed(**{self.cat: self.dumps(grown)}))
        self.assertNotEqual(after["evidence_fingerprint"], base["evidence_fingerprint"])

    def test_append_only_ledgers_scope_to_naming_rows_and_sections(self):
        src = [self.delta, self.dec, self.dead]
        base = self.fp(src)["evidence_fingerprint"]
        files = self.changed(
            **{
                self.dec: self.files[self.dec] + "\n## 2 Dec: unrelated\nother\n",
                self.dead: self.files[self.dead] + "other\tKILL\n",
            }
        )
        self.assertEqual(self.fp(src, files=files)["evidence_fingerprint"], base)
        named = self.changed(
            **{
                self.dec: self.files[self.dec]
                + "\n## 2 Dec\n2026-11-30-atlas-sparse-limits revisited\n"
            }
        )
        self.assertNotEqual(self.fp(src, files=named)["evidence_fingerprint"], base)
        row = self.changed(**{self.dead: self.files[self.dead] + "atlas\tREFUTED\n"})
        self.assertNotEqual(self.fp(src, files=row)["evidence_fingerprint"], base)

    def test_shared_tool_code_is_context_for_mining_not_for_positive_results(self):
        src = [self.delta, self.tool]
        files = self.changed(**{self.tool: "changed by later work\n"})
        self.assertEqual(
            self.fp(src)["evidence_fingerprint"], self.fp(src, files=files)["evidence_fingerprint"]
        )
        self.assertNotEqual(
            self.fp(src, "review")["evidence_fingerprint"],
            self.fp(src, "review", files=files)["evidence_fingerprint"],
        )

    def test_dedicated_evidence_and_delta_changes_still_invalidate(self):
        src = [self.delta, self.prod, self.cat, self.tool]
        base = self.fp(src)["evidence_fingerprint"]
        self.assertNotEqual(
            self.fp(src, files=self.changed(**{self.prod: "renewed registration\n"}))[
                "evidence_fingerprint"
            ],
            base,
        )
        self.assertNotEqual(
            self.fp(src, files=self.changed(**{self.delta: "amended\n"}))["evidence_fingerprint"],
            base,
        )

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
                return 0, "\n".join(
                    f"100644 blob {self.h(then_files[p])}\t{p}" for p in paths if p in then_files
                )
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
        receipt = {
            "topic": cand["key"],
            "evidence_fingerprint": legacy_old,
            "disposition": "not-news",
            "reason": "scoped null",
        }
        self.assertFalse(e.valid_receipt(cand, receipt))
        migrated = e.migrate_receipt(self._f(old), "p" * 40, cand, receipt)
        self.assertTrue(e.valid_receipt(cand, migrated))
        self.assertEqual(migrated["migrated_from"], legacy_old)
        # Own entry changed since the receipt: remains invalid (material).
        own = {**self.catalog, "families": [{**self.catalog["families"][0], "note": "revised"}]}
        cand2 = self.fp(src, files=self.changed(**{self.cat: self.dumps(own)}))
        self.assertFalse(
            e.valid_receipt(cand2, e.migrate_receipt(self._f(old), "p" * 40, cand2, receipt))
        )
        # Unreconstructable history or unreadable git: never falsely settled.
        wrong = {**receipt, "evidence_fingerprint": "0" * 64}
        self.assertFalse(
            e.valid_receipt(cand, e.migrate_receipt(self._f(old), "p" * 40, cand, wrong))
        )
        self.assertFalse(
            e.valid_receipt(
                cand, e.migrate_receipt(self._f(old, log_rc=1), "p" * 40, cand, receipt)
            )
        )
        # A receipt naming the current legacy identity is unchanged evidence.
        same = {**receipt, "evidence_fingerprint": cand["legacy_fingerprint"]}
        self.assertTrue(e.valid_receipt(cand, e.migrate_receipt(self._f({}), "p" * 40, cand, same)))


class AdministrativeDemandTests(unittest.TestCase):
    def test_editorial_records_do_not_attract_their_own_mining(self):
        blobs = {
            "frontier/deltas/a.md": "1",
            "frontier/deltas/b.md": "2",
            "frontier/deltas/c.md": "3",
            "frontier/editorial/" + "a" * 24 + ".json": "4",
            "docs/site/blog/2026-11-01-p.md": "5",
            "docs/notebook/r.md": "6",
        }
        deltas = {
            "frontier/deltas/a.md": {
                "claim": "none",
                "evidence": "frontier/editorial/" + "a" * 24 + ".json",
            },
            "frontier/deltas/b.md": {"claim": "card", "evidence": "docs/site/blog/2026-11-01-p.md"},
            "frontier/deltas/c.md": {
                "claim": "research",
                "evidence": "docs/site/blog/2026-11-01-p.md docs/notebook/r.md",
            },
        }
        got = e.mine_work({}, sorted(deltas), deltas, blobs, [{"id": "card"}])
        self.assertEqual(
            [c["finding"] for c in got.values()], ["Unmined research contribution: c.md"]
        )

    def test_duplicate_integration_receipts_collapse_2187_2188(self):
        head, squash, other = (
            "38e3101149a4525b9fc246a9b4d957c6789c5db1",
            "9d40883dab19fc530d3272198ad440ebd21844a1",
            "dba0e839998a53f6d8481d4ad0a11faf219d133b",
        )
        a = {
            "claim": "none",
            "outcome": "done",
            "evidence": f"PR #2139 (exact head {head}, squash {squash}); PR #2134 (audited at {other}, not merged)",
        }
        b = {
            "claim": "none",
            "outcome": "done",
            "evidence": f"PR #2139 (head {head}, squash {squash}); PR #2134 (head {other}, review comment #7333799200)",
        }
        self.assertEqual(e.receipt_identity(a), e.receipt_identity(b))
        paths = [
            "frontier/deltas/2026-12-02-buzzsaw-journal-review-integration.md",
            "frontier/deltas/2026-12-02-buzzsaw-transcript-integration.md",
        ]
        blobs = {p: str(i) for i, p in enumerate(paths)}
        got = e.mine_work({}, paths, dict(zip(paths, (b, a))), blobs)
        self.assertEqual(len(got), 1)
        only = next(iter(got.values()))
        self.assertEqual(only["sources"], sorted(paths))
        self.assertEqual(only["duplicates"], [paths[1]])
        # A different exact head, outcome or any non-PR evidence keeps distinct records.
        self.assertNotEqual(
            e.receipt_identity({**a, "evidence": a["evidence"].replace(head, "f" * 40)}),
            e.receipt_identity(b),
        )
        self.assertNotEqual(e.receipt_identity({**a, "outcome": "partial"}), e.receipt_identity(b))
        self.assertIsNone(
            e.receipt_identity({**a, "evidence": a["evidence"] + "; docs/notebook/r.md"})
        )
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
            return {
                "topic": key,
                "expires": (t0 + dt.timedelta(minutes=30)).isoformat(),
                "blog_tree": "tree",
                "session": session,
            }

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
        lease = {
            "topic": k2,
            "batch": k1,
            "session": "s",
            "released": False,
            "holder": "a",
            "instance": "i",
            "expires": "then",
        }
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
        self.assertFalse(
            e.editorial_record({"claim": "none"}, ["bench/new.txt", "docs/site/blog/p.md"])
        )
        self.assertTrue(
            e.editorial_record({"claim": "none"}, ["docs/site/blog/p.md", "frontier/deltas/x.md"])
        )
        # (5) A '#123' line is not a heading: a reversal inside a named section invalidates.
        before = "# D\n\n## 1 Dec: foo-claim\n#2100 merged.\nVerdict: ADOPT\n"
        after = before.replace("ADOPT", "REVERTED")
        self.assertNotEqual(
            e.scoped_value("docs/journal/decisions.md", before, ["foo-claim"]),
            e.scoped_value("docs/journal/decisions.md", after, ["foo-claim"]),
        )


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
            candidate = {
                "key": key,
                "evidence_fingerprint": "f" * 64,
                "sources": ["docs/premise.md"],
            }

            def snap(f, *_args):
                return {
                    "pin": f.git("rev-parse", "origin/master")[1],
                    "blog_tree": "t",
                    "candidates": {key: candidate},
                    "receipts": {},
                    "posts": {},
                    "cards": [],
                }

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
                threads = [
                    threading.Thread(target=take, args=(f, who))
                    for f, who in ((a, "editor-a"), (b, "editor-b"))
                ]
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
                with (
                    mock.patch.object(loser, "now", return_value=future),
                    mock.patch.object(loser, "read_open_prs", return_value=([], None)),
                ):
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
            cands = {
                k: {"key": k, "evidence_fingerprint": "f" * 64, "sources": ["docs/premise.md"]}
                for k in keys
            }

            def snap(f, *_args):
                return {
                    "pin": f.git("rev-parse", "origin/master")[1],
                    "blog_tree": "t",
                    "candidates": cands,
                    "receipts": {},
                    "posts": {},
                    "cards": [],
                }

            with (
                mock.patch.object(e, "read_snapshot", side_effect=snap),
                mock.patch.object(a, "read_open_prs", return_value=([], None)),
                mock.patch.object(b, "read_open_prs", return_value=([], None)),
            ):
                other = e.acquire(b, keys[1], "batch-b")
                leases, skipped = e.acquire_batch(a, keys, "batch-a")
            self.assertEqual([l["topic"] for l in leases], [keys[0], keys[2]])
            self.assertEqual([k for k, _ in skipped], [keys[1]])
            self.assertEqual(len({l["session"] for l in leases}), 1)
            self.assertEqual(len({l["expires"] for l in leases}), 1)
            for l in leases:
                a.mine(e.lease_id(l["topic"]), l["session"])
            b.mine(e.lease_id(keys[1]), other["session"])


class TestEditorialReadWindowFixture(unittest.TestCase):
    """Claim admission-read-window (slice 3): frozen private-remote editorial snapshot fixture.

    Tests exact equivalence, fail-closed safety/freshness invariants, concurrent races, batch
    fault fallbacks, and bounded immutable-read work inside `acquire`'s CAS window.
    """

    BULK_DELTAS = 40

    def setUp(self) -> None:
        import json
        import tempfile
        import test_frontier as tf

        self._td = tempfile.TemporaryDirectory(prefix="editorial-read-window-")
        self.sb = tf.FrontierSandbox(pathlib.Path(self._td.name))
        seed = self.sb.seed
        fr = seed / "frontier"
        (seed / "docs" / "site" / "blog").mkdir(parents=True, exist_ok=True)
        (seed / "docs" / "journal").mkdir(parents=True, exist_ok=True)
        (fr / "atlas").mkdir(parents=True, exist_ok=True)
        (fr / "editorial").mkdir(parents=True, exist_ok=True)

        # Include CRLF and leading/trailing whitespace to verify exact `git show` text parity.
        (seed / "docs" / "site" / "blog" / "2026-11-26-intro.md").write_bytes(
            b"\r\n# Intro\r\nSee docs/premise.md for background.\r\n\r\n"
        )
        (seed / "docs" / "site" / "blog" / "2026-11-27-other.md").write_text(
            "# Other\nUnrelated post.\n"
        )
        (fr / "atlas" / "catalog.json").write_text(
            json.dumps(
                {
                    "schema": 1,
                    "families": [
                        {"id": "shared-fam", "source": "frontier/deltas/2026-12-01-shared-pos.md"},
                        {"id": "other-fam", "source": "docs/other.md"},
                    ],
                },
                indent=2,
            )
            + "\n"
        )
        (seed / "docs" / "journal" / "decisions.md").write_text(
            "# Decisions\n\n## c1 decision\nNotes for c1.\n\n## unrelated\nOther.\n"
        )
        (fr / "dead-ends.tsv").write_text("id\tclaim\tnote\n1\tc1\tprior row\n2\tother\tnoise\n")
        (fr / "claims" / "idea-dormant.toml").write_text(
            tf._claim_toml(
                "idea-dormant", status="idea", premises=["frontier/deltas/2026-12-01-idea-pos.md"]
            )
        )
        (fr / "claims" / "idea-pf.toml").write_text(
            tf._claim_toml("idea-pf", status="idea")
            + "\n[[public_findings]]\n"
            + 'finding = "Dormant idea finding"\n'
            + 'kind = "advance"\n'
            + 'scope = "Only active when held or pending"\n'
            + 'evidence = ["docs/premise.md"]\n'
            + 'use = ["docs/premise.md"]\n'
            + 'activity = ["docs/premise.md"]\n'
        )
        (fr / "deltas" / "2026-11-26-baseline-old.md").write_text(
            "claim: c1\nby: codex\noutcome: done\nevidence: docs/premise.md\n\nOld.\n"
        )
        (fr / "blog" / "draft-card.toml").write_text(
            'id = "draft-card"\ntitle = "Draft"\nstatus = "idea"\nstage = "draft"\n'
            "editorial_topics = []\n"
        )
        tf._git(seed, "add", ".")
        tf._git(seed, "commit", "-m", "editorial baseline fixture")
        self.baseline = tf._git(seed, "rev-parse", "HEAD").strip()

        # Commit 2: config, 40 unmined deltas, 2 positive-verdict deltas, receipts (legacy + current + malformed).
        (fr / "editorial" / "config.json").write_text(
            json.dumps(
                {
                    "schema": 1,
                    "baseline": self.baseline,
                    "routine_mining": True,
                },
                indent=2,
            )
            + "\n"
        )
        for i in range(self.BULK_DELTAS):
            (fr / "deltas" / f"2026-12-02-work-{i:02d}.md").write_text(
                f"claim: c2\nby: codex\noutcome: done\nevidence: docs/premise.md\n\nWork {i}.\n"
            )
        self.idea_pos_path = "frontier/deltas/2026-12-01-idea-pos.md"
        (seed / "docs" / "idea-only-proof.md").write_text("Dedicated proof for idea-dormant.\n")
        (seed / self.idea_pos_path).write_text(
            "claim: idea-dormant\nby: codex\noutcome: done\nverdict: probe-pass\n"
            "evidence: docs/idea-only-proof.md\n\nIdea positive.\n"
        )
        self.shared_pos_path = "frontier/deltas/2026-12-01-shared-pos.md"
        (seed / self.shared_pos_path).write_text(
            "claim: c1\nby: codex\noutcome: done\nverdict: probe-pass\n"
            "evidence: docs/premise.md; frontier/atlas/catalog.json\n\nShared positive.\n"
        )
        tf._git(seed, "add", ".")
        tf._git(seed, "commit", "-m", "editorial work items")

        def blob_sha(path: str) -> str:
            return tf._git(seed, "rev-parse", f"HEAD:{path}").strip()

        # Legacy whole-blob receipt for shared_pos (will require historical migration after commit 3).
        self.key_shared = e.work_key(self.shared_pos_path)
        legacy_fp = e.digest(
            {
                p: blob_sha(p)
                for p in sorted(
                    [self.shared_pos_path, "docs/premise.md", "frontier/atlas/catalog.json"]
                )
            }
        )
        (fr / "editorial" / f"{self.key_shared}.json").write_text(
            json.dumps(
                {
                    "topic": self.key_shared,
                    "evidence_fingerprint": legacy_fp,
                    "disposition": "not-news",
                    "reason": "legacy whole-blob receipt for migration test",
                },
                indent=2,
            )
            + "\n"
        )

        # Current valid receipt for work-00.
        self.key_settled = e.work_key("frontier/deltas/2026-12-02-work-00.md")
        settled_fp = e.digest(
            {
                p: blob_sha(p)
                for p in sorted(["frontier/deltas/2026-12-02-work-00.md", "docs/premise.md"])
            }
        )
        (fr / "editorial" / f"{self.key_settled}.json").write_text(
            json.dumps(
                {
                    "topic": self.key_settled,
                    "evidence_fingerprint": settled_fp,
                    "disposition": "not-news",
                    "reason": "settled work-00",
                },
                indent=2,
            )
            + "\n"
        )

        # Malformed JSON receipt for work-01 (must be skipped without crashing, leaving work-01 checkable).
        self.key_target = e.work_key("frontier/deltas/2026-12-02-work-01.md")
        (fr / "editorial" / f"{self.key_target}.json").write_text("{not valid json\n")

        tf._git(seed, "add", ".")
        tf._git(seed, "commit", "-m", "editorial receipts")

        # Commit 3: unrelated append to catalog.json so key_shared triggers historical migrate_receipt.
        (fr / "atlas" / "catalog.json").write_text(
            json.dumps(
                {
                    "schema": 1,
                    "families": [
                        {"id": "shared-fam", "source": "frontier/deltas/2026-12-01-shared-pos.md"},
                        {"id": "other-fam", "source": "docs/other.md"},
                        {"id": "unrelated-append", "source": "docs/unrelated.md"},
                    ],
                },
                indent=2,
            )
            + "\n"
        )
        tf._git(seed, "add", ".")
        tf._git(seed, "commit", "-m", "unrelated catalog append")
        tf._git(seed, "push", "origin", "master")
        self.tip = tf._git(seed, "rev-parse", "HEAD").strip()

        self.a_dir = self.sb.clone("editor-a")
        self.b_dir = self.sb.clone("editor-b")
        self.a = tf._load_frontier_module(self.a_dir)
        self.b = tf._load_frontier_module(self.b_dir)

    def tearDown(self) -> None:
        self._td.cleanup()

    def _reference_read_snapshot(self, f, all_holds, prs):
        """Per-file `git show` reference implementation of `read_snapshot` (pre-batching baseline)."""
        import json
        import tomllib

        rc, pin = f.git("rev-parse", "origin/master")
        self.assertEqual(rc, 0)

        def tree_at(ref, *pathspec):
            rc, tree = f.git("ls-tree", "-r", "--full-tree", ref, "--", *pathspec)
            self.assertEqual(rc, 0)
            found = {}
            for line in tree.splitlines():
                meta, sep, path = line.partition("\t")
                parts = meta.split()
                if sep and len(parts) == 3 and parts[1] == "blob":
                    found[path] = parts[2]
            return found

        blobs = tree_at(pin)

        def read(path):
            rc, body = f.git("show", f"{pin}:{path}")
            if rc:
                raise ValueError(f"{path} unavailable")
            return body

        def grep(pattern, path):
            rc, names = f.git("grep", "-l", "-E", pattern, pin, "--", path)
            self.assertIn(rc, (0, 1))
            return {s.split(":", 1)[1] for s in names.splitlines() if ":" in s}

        cfg = json.loads(read(e.CONFIG))
        unmined = e.new_work(blobs, tree_at(cfg["baseline"], "frontier/deltas/"))
        pending = {
            f.claim_header(p.get("body"))
            for p in prs
            if not p.get("draft") and e.PIN.fullmatch((p.get("head") or {}).get("sha") or "")
        }
        held = {cid for cid, (_, lease) in all_holds.items() if f.live(lease)}
        paths = grep(
            r'^status[[:space:]]*=[[:space:]]*"(open|review|blocked)"|^\[\[public_findings\]\]',
            "frontier/claims/",
        )
        paths |= {f"frontier/claims/{cid}.toml" for cid in pending | held if cid}
        claims = [
            tomllib.loads(read(p)) for p in sorted(paths) if p in blobs and p.endswith(".toml")
        ]
        delta_paths = grep(
            r"^verdict:[[:space:]]*(probe-pass|diagnostic-pass|adoption-pass|ci-pass)[[:space:]]*$",
            "frontier/deltas/",
        ) | set(unmined)
        deltas = {p: e.parse_delta(read(p)) for p in sorted(delta_paths) if p in blobs}
        cards = [
            tomllib.loads(read(p))
            for p in sorted(blobs)
            if p.startswith("frontier/blog/") and p.endswith(".toml")
        ]
        posts = {p: sha for p, sha in blobs.items() if e.POST.fullmatch(p)}
        rc, blog_tree = f.git("rev-parse", f"{pin}:docs/site/blog")
        self.assertEqual(rc, 0)
        candidates = e.discover(claims, deltas, blobs, pending=pending, held=held)
        stats = {}
        e.mine_work(candidates, unmined, deltas, blobs, cards, stats)
        e.refine_fingerprints(candidates, blobs, read)
        all_claims = {
            p: tomllib.loads(read(p))
            for p in sorted(blobs)
            if p.startswith("frontier/claims/") and p.endswith(".toml")
        }
        e.add_research_intent(candidates, stats, all_claims, blobs, read, posts)
        receipts = {}
        for key in candidates:
            path = e.receipt_path(key)
            if path in blobs:
                try:
                    receipts[key] = e.migrate_receipt(
                        f, pin, candidates[key], json.loads(read(path))
                    )
                    stats["migrated"] = stats.get("migrated", 0) + (
                        "migrated_from" in receipts[key]
                    )
                except ValueError:
                    pass
        return {
            "pin": pin,
            "blog_tree": blog_tree,
            "posts": posts,
            "cards": cards,
            "candidates": candidates,
            "receipts": receipts,
            "routine_mining": cfg.get("routine_mining", True),
            "stats": stats,
            "read": read,
        }

    def _assert_snapshots_equal(self, got, ref):
        for field in (
            "pin",
            "blog_tree",
            "posts",
            "cards",
            "candidates",
            "receipts",
            "routine_mining",
            "stats",
        ):
            self.assertEqual(got[field], ref[field], field)
        for p in (
            "docs/site/blog/2026-11-26-intro.md",
            "frontier/atlas/catalog.json",
            self.shared_pos_path,
        ):
            self.assertEqual(got["read"](p), ref["read"](p), p)

    def test_snapshot_equivalence_and_batched_subprocess_budget(self) -> None:
        from unittest import mock

        ref_empty = self._reference_read_snapshot(self.a, {}, [])
        dyn_holds = {
            "idea-dormant": (
                "0" * 40,
                {"holder": "x", "expires": "2999-01-01T00:00:00+00:00", "released": False},
            )
        }
        dyn_prs = [
            {
                "number": 99,
                "draft": False,
                "state": "open",
                "body": "Claim: idea-pf\n",
                "head": {"sha": "a" * 40, "ref": "x"},
                "base": {"ref": "master"},
            }
        ]
        ref_dyn = self._reference_read_snapshot(self.a, dyn_holds, dyn_prs)

        # Sanity: dynamic pending/held actually changes discovery on this fixture.
        self.assertEqual(ref_empty["candidates"][e.work_key(self.idea_pos_path)]["kind"], "mining")
        self.assertEqual(ref_dyn["candidates"][e.work_key(self.idea_pos_path)]["kind"], "review")
        self.assertGreater(len(ref_dyn["candidates"]), len(ref_empty["candidates"]))
        self.assertIn("migrated_from", ref_empty["receipts"][self.key_shared])
        self.assertNotIn(self.key_target, ref_empty["receipts"])

        # Count subprocesses during read_snapshot.
        calls = []
        real_run = self.a.subprocess.run

        def counting(cmd, *args, **kwargs):
            calls.append(tuple(cmd[3:5]))
            return real_run(cmd, *args, **kwargs)

        with mock.patch.object(self.a.subprocess, "run", counting):
            got_empty = e.read_snapshot(self.a, {}, [])
        self._assert_snapshots_equal(got_empty, ref_empty)
        self.assertLessEqual(
            len(calls),
            20,
            f"expected batched read_snapshot (<=20 git calls), got {len(calls)}: {calls[:10]}",
        )

        got_dyn = e.read_snapshot(self.a, dyn_holds, dyn_prs)
        self._assert_snapshots_equal(got_dyn, ref_dyn)

    def test_acquire_cas_window_prepares_immutable_reads_before_epoch(self) -> None:
        from unittest import mock

        cas_calls = []
        in_cas = False
        real_snap = self.a.admission_snapshot
        real_write = self.a.write_lease
        real_holds = self.a.holds
        real_exact = e.exact_hold
        real_flags = self.a.open_flags
        real_limit = self.a.reservation_limit
        real_run = self.a.subprocess.run
        skip_depth = 0

        def wrapped_snap():
            nonlocal in_cas
            out = real_snap()
            in_cas = True
            return out

        def wrapped_write(*args, **kwargs):
            nonlocal in_cas
            in_cas = False
            return real_write(*args, **kwargs)

        def _skip(fn):
            def inner(*args, **kwargs):
                nonlocal skip_depth
                skip_depth += 1
                try:
                    return fn(*args, **kwargs)
                finally:
                    skip_depth -= 1

            return inner

        def counting(cmd, *args, **kwargs):
            if in_cas and skip_depth == 0:
                cas_calls.append(tuple(cmd[3:5]))
            return real_run(cmd, *args, **kwargs)

        with (
            mock.patch.object(self.a, "admission_snapshot", wrapped_snap),
            mock.patch.object(self.a, "write_lease", wrapped_write),
            mock.patch.object(self.a, "holds", _skip(real_holds)),
            mock.patch.object(e, "exact_hold", _skip(real_exact)),
            mock.patch.object(self.a, "open_flags", _skip(real_flags)),
            mock.patch.object(self.a, "reservation_limit", _skip(real_limit)),
            mock.patch.object(self.a, "read_open_prs", return_value=([], None)),
            mock.patch.object(self.a.subprocess, "run", counting),
        ):
            lease = e.acquire(self.a, self.key_target, "editor-a")

        self.assertEqual(lease["topic"], self.key_target)
        self.a.mine(e.lease_id(self.key_target), lease["session"])
        # No per-file git show, ls-tree, grep, log or cat-file reads for snapshot content inside the CAS window.
        heavy = [
            c for c in cas_calls if c and c[0] in ("show", "ls-tree", "grep", "log", "cat-file")
        ]
        self.assertEqual(heavy, [], f"immutable source reads ran inside CAS window: {heavy[:10]}")

    def test_fail_closed_on_moved_pin_epoch_race_and_dynamic_gates(self) -> None:
        from unittest import mock
        import test_frontier as tf

        key_a = e.work_key("frontier/deltas/2026-12-02-work-02.md")
        key_b = e.work_key("frontier/deltas/2026-12-02-work-03.md")
        key_c = e.work_key("frontier/deltas/2026-12-02-work-04.md")

        # 1. Dynamic pending handoff PR appearing inside CAS window must refuse.
        handoff_pr = [
            {
                "number": 500,
                "state": "open",
                "draft": False,
                "body": "Claim: none\n",
                "head": {"ref": e.branch_prefix(key_a) + "deadbeef1234", "sha": "b" * 40},
                "base": {"ref": "master"},
            }
        ]
        with mock.patch.object(self.a, "read_open_prs", return_value=(handoff_pr, None)):
            with self.assertRaisesRegex(ValueError, "handoff:"):
                e.acquire(self.a, key_a, "editor-a")

        # 2. Epoch movement during CAS window must fail acquisition with no hold written.
        real_prs = self.a.read_open_prs

        def race_epoch():
            self.sb.run_frontier(self.b_dir, "claim", "c3", "--by", "editor-b")
            return [], None

        with mock.patch.object(self.a, "read_open_prs", side_effect=race_epoch):
            with self.assertRaisesRegex(ValueError, "acquisition lost or refused"):
                e.acquire(self.a, key_a, "editor-a")
        self.assertNotIn(e.lease_id(key_a), self.a.holds())
        _ = real_prs

        # 3. Dynamic held `idea` claim changes discovery inside CAS window; acquire uses fresh fingerprint.
        dyn_holds_real = self.a.holds
        idea_pos_key = e.work_key(self.idea_pos_path)
        live_idea = (
            "1" * 40,
            {
                "holder": "editor-b",
                "expires": "2999-01-01T00:00:00+00:00",
                "released": False,
                "owned_paths": [],
                "mechanisms": [],
            },
        )

        def holds_with_idea(*args, **kwargs):
            h = dyn_holds_real(*args, **kwargs)
            h["idea-dormant"] = live_idea
            return h

        ref_dyn = self._reference_read_snapshot(self.a, {"idea-dormant": live_idea}, [])
        with (
            mock.patch.object(self.a, "holds", side_effect=holds_with_idea),
            mock.patch.object(self.a, "reservation_limit", return_value=10),
            mock.patch.object(self.a, "read_open_prs", return_value=([], None)),
        ):
            lease_dyn = e.acquire(self.a, idea_pos_key, "editor-a")
        self.assertEqual(
            lease_dyn["evidence_fingerprint"],
            ref_dyn["candidates"][idea_pos_key]["evidence_fingerprint"],
        )

        # 4. Capacity reached and path overlap refuse.
        with (
            mock.patch.object(self.a, "reservation_limit", return_value=0),
            mock.patch.object(self.a, "read_open_prs", return_value=([], None)),
        ):
            with self.assertRaisesRegex(ValueError, "live hold capacity reached"):
                e.acquire(self.a, key_b, "editor-a")

        overlap_hold = (
            "2" * 40,
            {
                "holder": "other",
                "expires": "2999-01-01T00:00:00+00:00",
                "released": False,
                "owned_paths": [e.receipt_path(key_b)],
                "mechanisms": [],
            },
        )

        def holds_overlap(*args, **kwargs):
            h = dyn_holds_real(*args, **kwargs)
            h["other-claim"] = overlap_hold
            return h

        with (
            mock.patch.object(self.a, "holds", side_effect=holds_overlap),
            mock.patch.object(self.a, "reservation_limit", return_value=10),
            mock.patch.object(self.a, "read_open_prs", return_value=([], None)),
        ):
            with self.assertRaisesRegex(ValueError, "overlaps another live reservation"):
                e.acquire(self.a, key_b, "editor-a")

        # 5. Open flag on assessment sources and quiet/drain must refuse.
        with (
            mock.patch.object(
                self.a,
                "open_flags",
                return_value=[(pathlib.Path("f.md"), {"flags": ["docs/premise.md"]})],
            ),
            mock.patch.object(self.a, "reservation_limit", return_value=10),
            mock.patch.object(self.a, "read_open_prs", return_value=([], None)),
        ):
            with self.assertRaisesRegex(ValueError, "open flag on assessment"):
                e.acquire(self.a, key_b, "editor-a")

        with mock.patch.object(self.a, "rest_state", return_value=("quiet", None, "QUIET: test")):
            with self.assertRaisesRegex(ValueError, "QUIET: test"):
                e.acquire(self.a, key_b, "editor-a")

        with mock.patch.object(self.a, "rest_state", return_value=("drain", None, "DRAIN: cap 0")):
            with self.assertRaisesRegex(ValueError, "DRAIN: cap 0"):
                e.acquire(self.a, key_b, "editor-a")

        # 6. Changed source pin between pre-epoch preparation and CAS window must fail closed.
        real_adm = self.a.admission_snapshot

        def advance_master_at_epoch():
            epoch = real_adm()
            (self.sb.seed / "docs" / "extra-pin-move.md").write_text("moved\n")
            tf._git(self.sb.seed, "add", ".")
            tf._git(self.sb.seed, "commit", "-m", "advance master mid-acquire")
            tf._git(self.sb.seed, "push", "origin", "master")
            tf._git(self.a_dir, "fetch", "-q", "origin", "master")
            return epoch

        with (
            mock.patch.object(self.a, "admission_snapshot", side_effect=advance_master_at_epoch),
            mock.patch.object(self.a, "reservation_limit", return_value=10),
            mock.patch.object(self.a, "read_open_prs", return_value=([], None)),
        ):
            with self.assertRaisesRegex(ValueError, "master unavailable or moved|snapshot moved"):
                e.acquire(self.a, key_c, "editor-a")
        self.assertNotIn(e.lease_id(key_c), self.a.holds())

    def test_concurrent_same_and_disjoint_acquisitions_real_snapshot(self) -> None:
        import threading
        from unittest import mock

        same_key = e.work_key("frontier/deltas/2026-12-02-work-05.md")
        disjoint_a = e.work_key("frontier/deltas/2026-12-02-work-06.md")
        disjoint_b = e.work_key("frontier/deltas/2026-12-02-work-07.md")
        barrier = threading.Barrier(2)
        results = []

        def contend(f, who):
            with mock.patch.object(f, "read_open_prs", return_value=([], None)):
                barrier.wait()
                try:
                    results.append((f, e.acquire(f, same_key, who)))
                except (ValueError, SystemExit):
                    pass

        threads = [
            threading.Thread(target=contend, args=(f, who))
            for f, who in ((self.a, "editor-a"), (self.b, "editor-b"))
        ]
        for t in threads:
            t.start()
        for t in threads:
            t.join()
        self.assertEqual(len(results), 1)
        winner, lease = results[0]
        loser = self.b if winner is self.a else self.a
        with self.assertRaises(SystemExit):
            loser.mine(e.lease_id(same_key), lease["session"])

        # Disjoint topics both succeed.
        with mock.patch.object(self.a, "read_open_prs", return_value=([], None)):
            la = e.acquire(self.a, disjoint_a, "editor-a")
        with mock.patch.object(self.b, "read_open_prs", return_value=([], None)):
            lb = e.acquire(self.b, disjoint_b, "editor-b")
        self.a.mine(e.lease_id(disjoint_a), la["session"])
        self.b.mine(e.lease_id(disjoint_b), lb["session"])

    def test_batch_fault_injection_falls_back_cleanly(self) -> None:
        from unittest import mock

        ref = self._reference_read_snapshot(self.a, {}, [])
        faults = [
            (1, b""),
            (0, b"0" * 40 + b" blob 99\nshort"),
            (0, b"nonsense header\n"),
            (0, b"0" * 40 + b" missing\ntrailing"),
            (0, b"0" * 40 + b" tree 0\n\n"),
        ]
        for rc, out in faults:
            with mock.patch.object(self.a, "_cat_file_batch", return_value=(rc, out)):
                got = e.read_snapshot(self.a, {}, [])
            self._assert_snapshots_equal(got, ref)

    def test_acquire_batch_prepares_once_and_stops_on_moved_master(self) -> None:
        from unittest import mock
        import test_frontier as tf

        keys = [e.work_key(f"frontier/deltas/2026-12-02-work-{i:02d}.md") for i in (10, 11, 12)]
        cat_calls = 0
        real_cat = self.a._cat_file_batch

        def count_cat(specs):
            nonlocal cat_calls
            cat_calls += 1
            return real_cat(specs)

        # Count only editorial batch calls (distinct from holds' `:lease.toml` specs).
        editorial_batches = 0

        def count_editorial_cat(specs):
            nonlocal editorial_batches
            if specs and not any(s.endswith(":lease.toml") for s in specs):
                editorial_batches += 1
            return count_cat(specs)

        with (
            mock.patch.object(self.a, "_cat_file_batch", side_effect=count_editorial_cat),
            mock.patch.object(self.a, "reservation_limit", return_value=20),
            mock.patch.object(self.a, "read_open_prs", return_value=([], None)),
        ):
            leases, skipped = e.acquire_batch(self.a, keys, "editor-a")
        self.assertEqual([l["topic"] for l in leases], keys)
        self.assertEqual(skipped, [])
        self.assertEqual(
            editorial_batches,
            1,
            f"expected 1 editorial batch across 3-item acquire_batch, got {editorial_batches}",
        )

        # Now move master after the first topic of a new batch: topic 1 kept, topic 2 stops cleanly.
        keys2 = [e.work_key(f"frontier/deltas/2026-12-02-work-{i:02d}.md") for i in (13, 14)]
        call_n = 0
        real_write = self.a.write_lease

        def move_after_first(*args, **kwargs):
            nonlocal call_n
            res = real_write(*args, **kwargs)
            call_n += 1
            if call_n == 1:
                (self.sb.seed / "docs" / "batch-move.md").write_text("moved\n")
                tf._git(self.sb.seed, "add", ".")
                tf._git(self.sb.seed, "commit", "-m", "move master mid-batch")
                tf._git(self.sb.seed, "push", "origin", "master")
                tf._git(self.a_dir, "fetch", "-q", "origin", "master")
            return res

        with (
            mock.patch.object(self.a, "write_lease", side_effect=move_after_first),
            mock.patch.object(self.a, "reservation_limit", return_value=20),
            mock.patch.object(self.a, "read_open_prs", return_value=([], None)),
        ):
            leases2, skipped2 = e.acquire_batch(self.a, keys2, "editor-a")
        self.assertEqual([l["topic"] for l in leases2], [keys2[0]])
        self.assertEqual(len(skipped2), 1)
        self.assertIn("moved", skipped2[0][1])

    def test_migration_cache_key_respects_dynamic_users_and_isolates_mutations(self) -> None:
        import json
        import test_frontier as tf

        seed = self.sb.seed
        fr = seed / "frontier"
        delta_rel = "frontier/deltas/2026-12-03-scoped-dyn-user.md"
        (fr / "claims" / "idea-scoped-user.toml").write_text(
            tf._claim_toml("idea-scoped-user", status="idea", premises=[delta_rel])
        )
        (seed / delta_rel).write_text(
            "claim: c1\nby: codex\noutcome: done\nverdict: probe-pass\n"
            "evidence: docs/premise.md; docs/journal/decisions.md\n\nScoped dynamic user test.\n"
        )
        (seed / "docs" / "journal" / "decisions.md").write_text(
            "# Decisions\n\n## c1 decision\nNotes for c1.\n\n"
            "## idea-scoped-user\nHistorical note for idea-scoped-user.\n\n"
            "## unrelated\nOther.\n"
        )
        tf._git(seed, "add", ".")
        tf._git(seed, "commit", "-m", "add scoped dynamic user delta")

        def blob_sha(path: str) -> str:
            return tf._git(seed, "rev-parse", f"HEAD:{path}").strip()

        key_dyn = e.work_key(delta_rel)
        legacy_fp = e.digest(
            {
                p: blob_sha(p)
                for p in sorted([delta_rel, "docs/premise.md", "docs/journal/decisions.md"])
            }
        )
        (fr / "editorial" / f"{key_dyn}.json").write_text(
            json.dumps(
                {
                    "topic": key_dyn,
                    "evidence_fingerprint": legacy_fp,
                    "disposition": "covered",
                    "reason": "legacy receipt with posts dict",
                    "posts": {
                        "docs/site/blog/2026-11-26-intro.md": blob_sha(
                            "docs/site/blog/2026-11-26-intro.md"
                        )
                    },
                },
                indent=2,
            )
            + "\n"
        )
        tf._git(seed, "add", ".")
        tf._git(seed, "commit", "-m", "add legacy receipt for scoped dynamic user")

        # Remove the section mentioning idea-scoped-user while leaving c1's section intact.
        # At the new pin, evidence_fingerprint is identical with or without idea-scoped-user in users,
        # but at the receipt commit the historical relevant evidence differed when idea-scoped-user is active.
        (seed / "docs" / "journal" / "decisions.md").write_text(
            "# Decisions\n\n## c1 decision\nNotes for c1.\n\n## unrelated\nOther.\n"
        )
        tf._git(seed, "add", ".")
        tf._git(seed, "commit", "-m", "remove idea-scoped-user section from decisions")
        tf._git(seed, "push", "origin", "master")
        tf._git(self.a_dir, "fetch", "-q", "origin", "master")

        prepared = e.prepare_snapshot(self.a)
        static_ref = self._reference_read_snapshot(self.a, {}, [])
        static_got = e.read_snapshot(self.a, {}, [], prepared)
        self._assert_snapshots_equal(static_got, static_ref)
        self.assertIn("migrated_from", static_got["receipts"][key_dyn])

        live_scoped = {
            "idea-scoped-user": (
                "3" * 40,
                {
                    "holder": "editor-b",
                    "expires": "2999-01-01T00:00:00+00:00",
                    "released": False,
                },
            )
        }
        dyn_ref = self._reference_read_snapshot(self.a, live_scoped, [])
        dyn_got = e.read_snapshot(self.a, live_scoped, [], prepared)
        self._assert_snapshots_equal(dyn_got, dyn_ref)
        self.assertEqual(
            dyn_got["candidates"][key_dyn]["evidence_fingerprint"],
            static_got["candidates"][key_dyn]["evidence_fingerprint"],
        )
        self.assertNotIn("migrated_from", dyn_got["receipts"][key_dyn])

        # Mutating a nested dict on a returned receipt must not leak across dynamic read_snapshot calls.
        other_live = {
            "idea-dormant": (
                "4" * 40,
                {
                    "holder": "editor-b",
                    "expires": "2999-01-01T00:00:00+00:00",
                    "released": False,
                },
            )
        }
        first = e.read_snapshot(self.a, other_live, [], prepared)
        first["receipts"][key_dyn]["posts"]["injected"] = "0" * 40
        second = e.read_snapshot(self.a, other_live, [], prepared)
        self.assertNotIn("injected", second["receipts"][key_dyn]["posts"])


if __name__ == "__main__":
    unittest.main()


class ResearchIntentIntegrationTests(unittest.TestCase):
    """The research-intent candidate rides the ordinary editorial reservation and receipt."""

    def setUp(self):
        self.purpose = "docs/journal/2026-11-30-programme.md"
        self.card_path = "frontier/claims/prog.toml"
        self.claims = {
            self.card_path: {
                "id": "prog",
                "programme": True,
                "status": "open",
                "question": "q",
                "premises": [self.purpose],
            },
            "frontier/claims/lone.toml": {
                "id": "lone",
                "programme": True,
                "status": "open",
                "premises": [],
            },
        }
        self.text = {self.purpose: "Purpose.", "docs/site/blog/2026-12-01-p.md": "no citation"}
        self.blobs = {**{p: "x" for p in self.text}, **{p: "y" for p in self.claims}}
        self.posts = {"docs/site/blog/2026-12-01-p.md": "x"}

    def build(self, read=None):
        stats = {}
        cands = e.add_research_intent(
            {}, stats, self.claims, self.blobs, read or self.text.__getitem__, self.posts
        )
        return cands, stats

    def test_candidate_states_dispatch_through_coverage_state(self):
        cands, stats = self.build()
        self.assertEqual(stats["research_intent_unrecorded"], ["lone"])
        ((key, c),) = cands.items()
        self.assertEqual(e.coverage_state(c, None, {}, "tree", [])[0], "check")
        r = {
            "topic": key,
            "kind": "research-intent",
            "evidence_fingerprint": c["evidence_fingerprint"],
            "inputs": c["inputs"],
            "disposition": "drift",
            "reason": "proxy replaced purpose",
            "remedy": "renew valuation",
        }
        self.assertEqual(e.coverage_state(c, r, {}, "tree", [])[0], "finding")
        self.assertEqual(e.assessment_state(c, r, {}, "tree", [])[0], "finding")
        self.assertTrue(e.valid_receipt(c, r))
        lines = e.format_intent("check", key, c)
        self.assertTrue(any(f"editorial_pressure.py take {key}" in x for x in lines))
        self.assertTrue(any("exposition gap" in x for x in lines))

    def test_projection_failure_is_unknown_not_absence(self):
        def broken(path):
            raise OSError("object store unavailable")

        cands, stats = self.build(broken)
        self.assertEqual(cands, {})
        self.assertIn("object store unavailable", stats["research_intent_error"])
