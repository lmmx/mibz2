import copy
import importlib.util
import pathlib
import unittest

script = pathlib.Path(__file__).resolve().parents[1] / ".github/scripts/repair_pr_footer.py"
spec = importlib.util.spec_from_file_location("repair_pr_footer", script)
bot = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bot)
REPO = "example/repo"
SHA = "a" * 40
ID = 123
NUMBER = 42
PR = f"repos/{REPO}/pulls/{NUMBER}"
RUN = f"repos/{REPO}/actions/runs/{ID}"
FOOTER = bot.FOOTER


class Fixture:
    def __init__(self):
        self.run = dict(id=ID, path=bot.WORKFLOW, event="pull_request",
                        status="completed", conclusion="failure", run_attempt=1,
                        repository=dict(full_name=REPO),
                        head_repository=dict(full_name=REPO), head_sha=SHA,
                        pull_requests=[dict(number=NUMBER, head=dict(sha=SHA),
                                            base=dict(ref="master"))])
        self.pr = dict(number=NUMBER, state="open", body="Claim: test\n\nUseful text.\n\n---\n"+FOOTER,
                       base=dict(ref="master", repo=dict(full_name=REPO)),
                       head=dict(sha=SHA, repo=dict(full_name=REPO)))
        self.calls = []
        self.before_patch = None
        self.reappend = False
        self.pr_reads = 0

    def api(self, method, path, payload=None):
        self.calls.append((method, path, payload))
        if method == "GET" and path == RUN:
            return copy.deepcopy(self.run)
        if method == "GET" and path == PR:
            self.pr_reads += 1
            if self.pr_reads == 2 and self.before_patch:
                self.before_patch(self.pr)
            return copy.deepcopy(self.pr)
        if method == "PATCH" and path == PR:
            self.pr["body"] = payload["body"]
            if self.reappend:
                self.pr["body"] += "\n"+FOOTER
            return copy.deepcopy(self.pr)
        if method == "POST" and path == RUN+"/rerun-failed-jobs":
            return None
        raise AssertionError((method, path))

    def repair(self, automatic=True):
        return bot.repair(self.api, REPO, ID, automatic=automatic)

    def writes(self):
        return [c for c in self.calls if c[0] != "GET"]


class RepairTests(unittest.TestCase):
    def test_exact_suffix_only(self):
        self.assertEqual(bot.strip_footer("keep\n\n---\n"+FOOTER+"\r\n"), "keep")
        self.assertEqual(bot.strip_footer("keep\r\n\r\n---\r\n"+FOOTER), "keep")
        self.assertEqual(bot.strip_footer(FOOTER), "")
        for body in (None, "", "keep", "quote "+FOOTER,
                     FOOTER+"\nmore", "keep\n"+FOOTER+" extra"):
            self.assertIsNone(bot.strip_footer(body))

    def test_patch_only_body_then_rerun(self):
        f = Fixture()
        self.assertIn("requested", f.repair())
        self.assertEqual(f.writes(), [
            ("PATCH", PR, {"body": "Claim: test\n\nUseful text."}),
            ("POST", RUN+"/rerun-failed-jobs", None)])
        self.assertEqual(f.pr["head"]["sha"], SHA)

    def test_no_footer_no_retry(self):
        f = Fixture()
        f.pr["body"] = "Co-authored-by: remains for checker"
        f.repair()
        self.assertEqual(f.writes(), [])

    def test_duplicate_footer_not_hidden(self):
        f = Fixture()
        f.pr["body"] = FOOTER+"\n"+FOOTER
        f.repair()
        self.assertEqual(f.pr["body"], FOOTER)

    def test_foreign_wrong_event_wrong_workflow_ambiguous(self):
        for key, value in [
            ("head_repository", {"full_name": "fork/repo"}),
            ("repository", {"full_name": "fork/repo"}),
            ("event", "push"), ("path", ".github/workflows/other.yml"),
            ("conclusion", "success"), ("status", "in_progress"),
            ("pull_requests", []), ("run_attempt", 2), ("head_sha", "bad")]:
            f = Fixture()
            f.run[key] = value
            f.repair()
            self.assertEqual(f.writes(), [], key)
        f = Fixture()
        f.run["pull_requests"] *= 2
        f.repair()
        self.assertEqual(f.writes(), [])

    def test_stale_head_closed_and_foreign_pr(self):
        for change in (
            lambda p: p["head"].update(sha="b"*40),
            lambda p: p.update(state="closed"),
            lambda p: p["head"]["repo"].update(full_name="fork/repo"),
            lambda p: p["base"].update(ref="other"),
        ):
            f = Fixture()
            change(f.pr)
            f.repair()
            self.assertEqual(f.writes(), [])

    def test_concurrent_edit_refuses(self):
        f = Fixture()
        f.before_patch = lambda p: p.update(body="new human edit\n"+FOOTER)
        f.repair()
        self.assertEqual(f.writes(), [])

    def test_reappend_refuses_rerun(self):
        f = Fixture()
        f.reappend = True
        with self.assertRaises(RuntimeError):
            f.repair()
        self.assertEqual([c[0] for c in f.writes()], ["PATCH"])

    def test_explicit_dispatch_can_repair_old_attempt(self):
        f = Fixture()
        f.run["run_attempt"] = 2
        f.repair(automatic=False)
        self.assertEqual([c[0] for c in f.writes()], ["PATCH", "POST"])


if __name__ == "__main__":
    unittest.main()
