"""bench/submit.sh and bench/receipt.sh against a scratch repository and a stand-in for gh: a
bundle is archived once, a different bundle under the same run is refused, and a failed push
keeps the bundle, so the same command retries it. With "# receipts: evidence" (mibz2's queue)
the run's evidence receipt is published beside the bundle and gh is never called; a repository
that still declares "# channel: N" gets its notice there once, addressed to nobody.

    python3 bench/test_submit.py
"""

import hashlib
import json
import os
import subprocess
import sys
import tarfile
import tempfile
import unittest
from pathlib import Path

PUBLISH = Path(__file__).resolve().parent / "submit.sh"

# gh's stand-in: `auth status` passes; `api` lists or appends to comments.json
FAKE_GH = r"""#!/usr/bin/env python3
import json, os, re, sys
store = os.environ["FAKE_COMMENTS"]
args = sys.argv[1:]
if args[:2] == ["auth", "status"]:
    sys.exit(0)
assert args[0] == "api", args
comments = json.load(open(store)) if os.path.exists(store) else []
if "--paginate" in args:
    jq = args[args.index("--jq") + 1]
    marker = re.search(r'contains\("(.*)"\)', jq).group(1)
    for c in comments:
        if marker in c["body"]:
            print(c["html_url"])
    sys.exit(0)
body = open(args[args.index("-F") + 1].split("=@", 1)[1]).read()
url = f"https://github.com/lmmx/mibz2/pull/145#issuecomment-{len(comments) + 1}"
comments.append({"body": body, "html_url": url, "path": args[1]})
json.dump(comments, open(store, "w"))
print(url)
"""


def git(cwd, *args):
    return subprocess.run(
        ["git", *args], cwd=cwd, check=True, capture_output=True, text=True
    ).stdout.strip()


class Submit(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.remote = self.tmp / "lmmx" / "mibz2.git"
        self.remote.parent.mkdir()
        git(self.tmp, "init", "-q", "--bare", str(self.remote))
        self.work = self.tmp / "work"
        self.work.mkdir()
        git(self.work, "init", "-q")
        git(self.work, "config", "user.name", "Test")
        git(self.work, "config", "user.email", "test@example.com")
        git(self.work, "remote", "add", "origin", str(self.remote))
        (self.work / "bench").mkdir()
        self.queue = self.work / "bench" / "workstation-queue.txt"
        self.queue.write_text("# the queue\n# repo: lmmx/mibz2\n# channel: 145\n")
        gh = self.tmp / "gh"
        gh.write_text(FAKE_GH)
        gh.chmod(0o755)
        self.env = {**os.environ, "GH": str(gh), "FAKE_COMMENTS": str(self.tmp / "comments.json")}
        for k in ("EVIDENCE_REPO", "EVIDENCE_CHANNEL", "EVIDENCE_REMOTE"):
            self.env.pop(k, None)

    def bundle(self, outcome, stamp="20261106T120000Z"):
        run = self.work / "target" / "three-team-policy" / stamp
        run.mkdir(parents=True, exist_ok=True)
        (run / "outcome.txt").write_text(outcome + "\n")
        (run / "commits.txt").write_text("head " + "a" * 40 + "\nbase " + "b" * 40 + "\n")
        (run / "inputs.txt").write_text("deadbeef  bin/ab-head\n")
        out = run.parent / f"{stamp}.tar.gz"
        with tarfile.open(out, "w:gz") as t:
            t.add(run, arcname=stamp)
        return out

    def submit(self, tarball):
        return subprocess.run(
            ["bash", str(PUBLISH), str(tarball)],
            cwd=self.work,
            env=self.env,
            capture_output=True,
            text=True,
        )

    def comments(self):
        return json.loads(Path(self.env["FAKE_COMMENTS"]).read_text())

    def test_archives_and_posts_once(self):
        tarball = self.bundle("VALID PASS")
        first = self.submit(tarball)
        self.assertEqual(first.returncode, 0, first.stderr)
        tree = git(self.remote, "ls-tree", "-r", "--name-only", "evidence")
        self.assertEqual(
            tree.split(),
            [
                "three-team-policy/20261106T120000Z.tar.gz",
                "three-team-policy/20261106T120000Z.tar.gz.sha256",
            ],
        )
        stored = subprocess.run(
            ["git", "show", "evidence:three-team-policy/20261106T120000Z.tar.gz"],
            cwd=self.remote,
            capture_output=True,
            check=True,
        ).stdout
        self.assertEqual(stored, tarball.read_bytes())
        [c] = self.comments()
        for line in (
            "FROM: workstation",
            "TYPE: LOG",
            "**Outcome:** VALID PASS",
            "head " + "a" * 40,
        ):
            self.assertIn(line, c["body"])
        self.assertNotIn("coordinator", c["body"])
        # again: nothing new committed or posted
        second = self.submit(tarball)
        self.assertEqual(second.returncode, 0, second.stderr)
        self.assertIn("already archived", second.stdout)
        self.assertIn("already posted", second.stdout)
        self.assertEqual(len(git(self.remote, "rev-list", "evidence").split()), 1)
        self.assertEqual(len(self.comments()), 1)

    def test_a_second_run_is_added_beside_the_first(self):
        self.assertEqual(self.submit(self.bundle("VALID PASS")).returncode, 0)
        self.assertEqual(self.submit(self.bundle("INVALID: x", "20261106T130000Z")).returncode, 0)
        self.assertEqual(
            len(git(self.remote, "ls-tree", "-r", "--name-only", "evidence").split()), 4
        )
        self.assertEqual(len(git(self.remote, "rev-list", "evidence").split()), 2)
        self.assertEqual(len(self.comments()), 2)

    def test_a_different_bundle_under_the_same_run_is_refused(self):
        self.assertEqual(self.submit(self.bundle("VALID PASS")).returncode, 0)
        other = self.submit(self.bundle("VALID FAIL"))
        self.assertNotEqual(other.returncode, 0)
        self.assertIn("different contents", other.stderr)
        self.assertEqual(len(self.comments()), 1)

    def test_a_failed_push_keeps_the_bundle_and_a_retry_submits_it(self):
        tarball = self.bundle("VALID PASS")
        moved = self.remote.with_suffix(".away")
        self.remote.rename(moved)
        failed = self.submit(tarball)
        self.assertNotEqual(failed.returncode, 0)
        self.assertTrue(tarball.exists())
        self.assertFalse(Path(self.env["FAKE_COMMENTS"]).exists())
        moved.rename(self.remote)
        self.assertEqual(self.submit(tarball).returncode, 0)
        self.assertEqual(len(self.comments()), 1)

    def test_a_remote_for_another_repository_is_refused(self):
        git(self.work, "remote", "set-url", "origin", str(self.tmp / "other.git"))
        r = self.submit(self.bundle("VALID PASS"))
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("not lmmx/mibz2", r.stderr)

    def test_the_channel_is_the_one_the_queue_file_declares(self):
        self.queue.write_text("# repo: lmmx/mibz2\n# channel: 7\n")
        r = self.submit(self.bundle("VALID PASS"))
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(
            [c["path"] for c in self.comments()], ["repos/lmmx/mibz2/issues/7/comments"]
        )

    def test_a_queue_file_declaring_neither_receipts_nor_channel_is_refused_and_the_bundle_kept(
        self,
    ):
        self.queue.write_text("# repo: lmmx/mibz2\n")
        tarball = self.bundle("VALID PASS")
        r = self.submit(tarball)
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("neither '# receipts: evidence' nor '# channel: N'", r.stderr)
        self.assertTrue(tarball.exists())
        self.assertFalse(Path(self.env["FAKE_COMMENTS"]).exists())


RECEIPT = Path(__file__).resolve().parent / "receipt.sh"
ATTEMPT = "bench-three-team/20261106T115900Z-" + "a" * 12

# gh's stand-in for repositories that keep receipts: any call is a failure
NO_GH = """#!/usr/bin/env python3
import os, sys
open(os.environ["FAKE_GH_CALLS"], "a").write(" ".join(sys.argv[1:]) + "\\n")
sys.exit(9)
"""


class Receipts(Submit):
    """mibz2's queue declares "# receipts: evidence" and no channel: nothing is posted."""

    def setUp(self):
        super().setUp()
        self.queue.write_text(
            "# the queue\n# repo: lmmx/mibz2\n# receipts: evidence\n"
            "bench-three-team  master  expect=25m  what\n"
        )
        gh = self.tmp / "gh"
        gh.write_text(NO_GH)
        self.env["FAKE_GH_CALLS"] = str(self.tmp / "gh-calls")
        self.env["WORKSTATION_ATTEMPT"] = ATTEMPT

    def receipt(self, attempt, event):
        return json.loads(git(self.remote, "show", f"evidence:receipts/{attempt}/{event}.json"))

    def receipt_sh(self, *args, **env):
        return subprocess.run(
            ["bash", str(RECEIPT), *args],
            cwd=self.work,
            env={**self.env, **env},
            capture_output=True,
            text=True,
        )

    def test_archives_and_publishes_the_evidence_receipt_once(self):
        tarball = self.bundle("VALID PASS")
        first = self.submit(tarball)
        self.assertEqual(first.returncode, 0, first.stderr)
        self.assertFalse(Path(self.env["FAKE_GH_CALLS"]).exists(), "gh was called")
        rec = self.receipt(ATTEMPT, "evidence")
        run = "three-team-policy/20261106T120000Z"
        self.assertEqual(rec["run"], run)
        self.assertEqual(rec["bundle"], f"{run}.tar.gz")
        self.assertEqual(rec["head"], "a" * 40)
        self.assertEqual(rec["outcome"], "VALID PASS")
        sidecar = git(self.remote, "show", f"evidence:{run}.tar.gz.sha256").split()[0]
        self.assertEqual(rec["sha256"], sidecar)
        # the receipt names the commit that archived the bundle, which holds it
        git(self.remote, "cat-file", "-e", f"{rec['evidence_commit']}:{run}.tar.gz")
        second = self.submit(tarball)
        self.assertEqual(second.returncode, 0, second.stderr)
        self.assertIn("already published", second.stdout)
        self.assertEqual(len(git(self.remote, "rev-list", "evidence").split()), 2)

    def test_without_an_attempt_only_the_bundle_is_archived(self):
        del self.env["WORKSTATION_ATTEMPT"]
        r = self.submit(self.bundle("VALID PASS"))
        self.assertEqual(r.returncode, 0, r.stderr)
        tree = git(self.remote, "ls-tree", "-r", "--name-only", "evidence").split()
        self.assertFalse([t for t in tree if t.startswith("receipts/")], tree)

    def test_a_checkout_left_at_an_old_pin_cannot_revive_the_channel(self):
        # origin's default branch declares receipts; the checked-out pin still names #145
        git(self.work, "add", "bench/workstation-queue.txt")
        git(self.work, "commit", "-q", "-m", "queue")
        git(self.work, "push", "-q", "origin", "HEAD:master")
        git(self.work, "fetch", "-q", "origin")
        git(self.work, "remote", "set-head", "origin", "master")
        self.queue.write_text("# repo: lmmx/mibz2\n# channel: 145\n")
        r = self.submit(self.bundle("VALID PASS"))
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertFalse(Path(self.env["FAKE_GH_CALLS"]).exists(), "gh was called")
        self.receipt(ATTEMPT, "evidence")

    def test_start_and_end_receipts_carry_the_pin_eta_and_exit(self):
        pin = "c" * 40
        r = self.receipt_sh("start", "bench-three-team", pin, "master", "/state/log", "x", "y")
        self.assertEqual(r.returncode, 0, r.stderr)
        attempt, started = r.stdout.split()[-2:]
        self.assertRegex(attempt, r"^bench-three-team/\d{8}T\d{6}Z-cccccccccccc$")
        rec = self.receipt(attempt, "started")
        self.assertEqual(
            (rec["pin"], rec["branch"], rec["args"], rec["started_at"]),
            (pin, "master", "x y", started),
        )
        self.assertEqual(rec["expect_seconds"], 1500)
        from datetime import datetime, timedelta

        t0 = datetime.strptime(started, "%Y-%m-%dT%H:%M:%SZ")
        self.assertEqual(rec["eta"], (t0 + timedelta(minutes=25)).strftime("%Y-%m-%dT%H:%M:%SZ"))
        self.assertEqual(
            rec["overdue_at"], (t0 + timedelta(minutes=50)).strftime("%Y-%m-%dT%H:%M:%SZ")
        )
        r = self.receipt_sh("end", attempt, "bench-three-team", pin, "3", started, "/state/log")
        self.assertEqual(r.returncode, 0, r.stderr)
        end = self.receipt(attempt, "ended")
        self.assertEqual((end["exit"], end["outcome"], end["started_at"]), (3, "failed", started))

    # The exploratory lane (owner sign-off, 21 December 2026): the label comes from the trusted
    # queue's lane= column, and every record of the run carries it; nothing else changes.
    def lane_queue(self, lane="lane=exploratory"):
        self.queue.write_text(
            "# repo: lmmx/mibz2\n# receipts: evidence\n"
            f"bench-three-team  master  expect=25m  {lane}  what\n"
            f"three-team-policy  master  expect=25m  pin={'a' * 40}  {lane}  what\n"
        )

    def test_an_exploratory_runs_start_and_end_receipts_are_labelled(self):
        self.lane_queue()
        pin = "c" * 40
        r = self.receipt_sh("start", "bench-three-team", pin, "master", "/state/log")
        self.assertEqual(r.returncode, 0, r.stderr)
        attempt, started = r.stdout.split()[-2:]
        self.assertEqual(self.receipt(attempt, "started")["lane"], "exploratory")
        r = self.receipt_sh("end", attempt, "bench-three-team", pin, "0", started, "/state/log")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(self.receipt(attempt, "ended")["lane"], "exploratory")
        r = self.receipt_sh(
            "interrupted",
            attempt.replace("-cccccccccccc", "-dddddddddddd"),
            "bench-three-team",
            "d" * 40,
            started,
            "/state/log",
            "power loss",
        )
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(
            self.receipt(attempt.replace("-cccccccccccc", "-dddddddddddd"), "ended")["lane"],
            "exploratory",
        )

    def test_a_production_runs_receipts_carry_no_lane(self):
        pin = "c" * 40
        r = self.receipt_sh("start", "bench-three-team", pin, "master", "/state/log")
        attempt, started = r.stdout.split()[-2:]
        self.receipt_sh("end", attempt, "bench-three-team", pin, "0", started, "/state/log")
        for event in ("started", "ended"):
            self.assertNotIn("lane", self.receipt(attempt, event))

    def test_a_label_in_the_description_or_another_recipes_row_is_not_the_lane(self):
        self.queue.write_text(
            "# repo: lmmx/mibz2\n# receipts: evidence\n"
            "bench-three-team  master  expect=25m  what lane=exploratory\n"
            "bench-other  master  lane=exploratory  what\n"
        )
        r = self.receipt_sh("start", "bench-three-team", "c" * 40, "master", "/state/log")
        self.assertNotIn("lane", self.receipt(r.stdout.split()[-2], "started"))

    def test_an_exploratory_bundle_is_archived_apart_and_its_evidence_receipt_says_so(self):
        self.lane_queue()
        tarball = self.bundle("VALID PASS")
        r = self.submit(tarball)
        self.assertEqual(r.returncode, 0, r.stderr)
        run = "three-team-policy/20261106T120000Z"
        tree = git(self.remote, "ls-tree", "-r", "--name-only", "evidence").split()
        self.assertIn(f"exploratory/{run}.tar.gz", tree)
        self.assertIn(f"exploratory/{run}.tar.gz.sha256", tree)
        self.assertNotIn(f"{run}.tar.gz", tree, "nothing under the recipe's own directory")
        rec = self.receipt(ATTEMPT, "evidence")
        self.assertEqual(
            (rec["lane"], rec["run"], rec["bundle"]),
            ("exploratory", run, f"exploratory/{run}.tar.gz"),
        )
        git(self.remote, "cat-file", "-e", f"{rec['evidence_commit']}:exploratory/{run}.tar.gz")
        again = self.submit(tarball)  # still once
        self.assertEqual(again.returncode, 0, again.stderr)
        self.assertEqual(len(git(self.remote, "rev-list", "evidence").split()), 2)

    def test_a_production_bundle_is_archived_where_it_always_was(self):
        r = self.submit(self.bundle("VALID PASS"))
        self.assertEqual(r.returncode, 0, r.stderr)
        tree = git(self.remote, "ls-tree", "-r", "--name-only", "evidence").split()
        self.assertIn("three-team-policy/20261106T120000Z.tar.gz", tree)
        self.assertFalse([t for t in tree if t.startswith("exploratory/")], tree)
        self.assertNotIn("lane", self.receipt(ATTEMPT, "evidence"))

    def test_a_cooperative_bundle_is_refused_in_the_exploratory_lane_before_anything_is_archived(
        self,
    ):
        self.lane_queue()
        tarball = self.bundle("VALID PASS")
        run = tarball.parent / tarball.name.removesuffix(".tar.gz")
        (run / "completeness.json").write_text(json.dumps({"completeness": "partial"}))
        with tarfile.open(tarball, "w:gz") as t:
            t.add(run, arcname=run.name)
        r = self.submit(tarball)
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("not part of the exploratory lane", r.stderr)
        self.assertEqual(
            subprocess.run(
                ["git", "rev-parse", "-q", "--verify", "evidence"],
                cwd=self.remote,
                capture_output=True,
            ).returncode,
            1,
            "nothing was archived",
        )

    def test_an_unestimated_or_malformed_expect_has_no_eta(self):
        self.queue.write_text(
            "# repo: lmmx/mibz2\n# receipts: evidence\n"
            "bench-a  master  what\nbench-b  master  expect=soon  what\n"
        )
        for recipe, declared in (("bench-a", ""), ("bench-b", "malformed")):
            r = self.receipt_sh("start", recipe, "d" * 40, "master", "")
            self.assertEqual(r.returncode, 0, r.stderr)
            rec = self.receipt(r.stdout.split()[-2], "started")
            self.assertEqual((rec["expect_seconds"], rec["eta"], rec["overdue_at"]), (None, "", ""))
            self.assertEqual(rec["expect_declared"], declared)

    def test_a_receipt_is_written_once(self):
        f = self.tmp / "r.json"
        f.write_text('{"a": 1}\n')
        self.assertEqual(self.receipt_sh("publish", ATTEMPT, "ended", str(f)).returncode, 0)
        self.assertIn(
            "already published", self.receipt_sh("publish", ATTEMPT, "ended", str(f)).stdout
        )
        f.write_text('{"a": 2}\n')
        r = self.receipt_sh("publish", ATTEMPT, "ended", str(f))
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("different contents", r.stderr)
        for bad in (
            ("publish", "x/y", "ended", str(f)),
            ("publish", ATTEMPT, "note", str(f)),
            ("start", "bench-a", "abc", "master", ""),
        ):
            self.assertNotEqual(self.receipt_sh(*bad).returncode, 0, bad)

    # the inherited channel tests do not apply to a repository without a channel
    test_archives_and_posts_once = None
    test_a_second_run_is_added_beside_the_first = None
    test_a_different_bundle_under_the_same_run_is_refused = None
    test_a_failed_push_keeps_the_bundle_and_a_retry_submits_it = None
    test_the_channel_is_the_one_the_queue_file_declares = None
    test_a_queue_file_declaring_neither_receipts_nor_channel_is_refused_and_the_bundle_kept = None


BUNDLE = Path(__file__).resolve().parent / "bundle.sh"


class BundleRecordsCommit(unittest.TestCase):
    """bench/bundle.sh records the checkout's commit when the recipe recorded no pin, so the
    queue's exact-pin ledger can read every bundle (incident 2026-11-30T012600Z-656beb)."""

    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.work = self.tmp / "work"
        self.work.mkdir()
        git(self.work, "init", "-q")
        git(self.work, "config", "user.name", "Test")
        git(self.work, "config", "user.email", "test@example.com")
        git(self.work, "commit", "-q", "--allow-empty", "-m", "c")
        self.head = git(self.work, "rev-parse", "HEAD")
        self.env = {**os.environ}
        self.env.pop("SUBMIT_BUNDLES", None)

    def run_dir(self, root):
        d = root / "target" / "release-scaling" / "run-20261130T001401Z"
        d.mkdir(parents=True)
        (d / "console.log").write_text("bench-release-scaling: v2 against v1\n")
        return d

    def bundle(self, d, cwd):
        subprocess.run(
            ["bash", str(BUNDLE), str(d)],
            cwd=cwd,
            env=self.env,
            check=True,
            capture_output=True,
            text=True,
        )
        with tarfile.open(f"{d}.tar.gz") as t:
            return {m.name: t.extractfile(m).read().decode() for m in t.getmembers() if m.isfile()}

    def test_a_bundle_without_a_pin_carries_the_checkout_head(self):
        d = self.run_dir(self.work)
        files = self.bundle(d, self.work)
        self.assertEqual(files[f"{d.name}/commit.txt"].strip(), self.head)

    def test_a_pin_the_recipe_recorded_is_left_alone(self):
        for name in ("commit.txt", "commits.txt", "provenance.json"):
            with self.subTest(name=name):
                root = self.tmp / name
                d = self.run_dir(root)
                (d / "recorded").mkdir()
                (d / "recorded" / name).write_text("c" * 40 + "\n")
                files = self.bundle(d, self.work)
                self.assertNotIn(f"{d.name}/commit.txt", files)
                self.assertEqual(files[f"{d.name}/recorded/{name}"].strip(), "c" * 40)

    def test_outside_a_checkout_nothing_is_written_and_the_bundle_still_packs(self):
        outside = self.tmp / "outside"
        outside.mkdir()
        self.env["GIT_CEILING_DIRECTORIES"] = str(self.tmp)
        d = self.run_dir(outside)
        files = self.bundle(d, outside)
        self.assertNotIn(f"{d.name}/commit.txt", files)
        self.assertIn(f"{d.name}/console.log", files)

    def test_a_file_left_out_for_size_is_named_with_its_size_and_hash(self):
        """A file of 50 MB or more stays out of the bundle but is named in bundle-omitted.txt,
        so its absence is visible and a recovered copy verifiable (pool concurrency sweep,
        8 December 2026)."""
        d = self.run_dir(self.work)
        big = d / "raw_runs.jsonl"
        with big.open("wb") as fh:
            fh.truncate(50 * 1024 * 1024)
        files = self.bundle(d, self.work)
        self.assertNotIn(f"{d.name}/raw_runs.jsonl", files)
        name, size, digest = files[f"{d.name}/bundle-omitted.txt"].strip().split("\t")
        self.assertEqual((name, int(size)), ("raw_runs.jsonl", 50 * 1024 * 1024))
        self.assertEqual(digest, hashlib.sha256(big.read_bytes()).hexdigest())

    def test_without_a_large_file_no_omission_record_is_written(self):
        d = self.run_dir(self.work)
        files = self.bundle(d, self.work)
        self.assertNotIn(f"{d.name}/bundle-omitted.txt", files)


if __name__ == "__main__":
    sys.exit(unittest.main())
