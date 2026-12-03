"""Outage, validation failure and exact-head fallback regression cases."""
import copy
import contextlib
import importlib.util
import io
from unittest.mock import patch
import pathlib
import sys
import subprocess
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
from frontier.tools.ci_checks import PRECOMMIT, effective_status
from frontier.tools.continuation import summarise_checks

HEAD = "a" * 40


class EquivalentValidation(unittest.TestCase):
    def setUp(self):
        self.run = dict(name=PRECOMMIT, head_sha=HEAD, app=dict(id=1, slug="github-actions"),
                        id=2, started_at="2026-12-03", status="completed", conclusion="success")
        self.status = dict(state="failure", statuses=[dict(context="pre-commit.ci - pr", state="failure")])

    def judge(self, runs=None, status=None, head=HEAD):
        return summarise_checks([self.run] if runs is None else runs,
                                self.status if status is None else status, head)[0]

    def test_outage_and_unexplained_external_result_require_equivalence(self):
        for state in ("error", "pending", "failure"):
            with self.subTest(state=state):
                st = dict(state=state, statuses=[dict(context="pre-commit.ci - pr", state=state)])
                self.assertNotEqual(self.judge([], st), "success")
                self.assertEqual(self.judge(status=st), "success")

    def test_genuine_fallback_failure_blocks(self):
        self.run["conclusion"] = "failure"
        self.assertEqual(self.judge(), "failure")
        self.assertEqual(self.judge(status=dict(state="success", statuses=[])), "failure")

    def test_no_stale_spoofed_skipped_or_pending_equivalence(self):
        for patch in ({"head_sha": "b" * 40}, {"app": {"id": 2, "slug": "other"}},
                      {"conclusion": "skipped"}, {"conclusion": "neutral"},
                      {"status": "in_progress"}, {"name": "almost pre-commit"}):
            with self.subTest(patch=patch):
                run = {**self.run, **patch}
                self.assertNotEqual(self.judge([run]), "success")
        self.assertNotEqual(self.judge(head=None), "success")

    def test_latest_failed_attempt_invalidates_old_success(self):
        failed = {**self.run, "id": 3, "conclusion": "failure"}
        self.assertEqual(self.judge([self.run, failed]), "failure")
        self.assertEqual(self.judge([failed, self.run]), "failure")

    def test_unrelated_status_and_check_failures_still_block(self):
        for state in ("failure", "error", "pending"):
            st = copy.deepcopy(self.status)
            st["statuses"].append(dict(context="other", state=state))
            self.assertNotEqual(self.judge(status=st), "success")
        self.assertEqual(self.judge([self.run, {**self.run, "name": "typing", "conclusion": "failure"}]), "failure")

    def test_unexplained_aggregate_without_contexts_is_not_erased(self):
        self.assertEqual(self.judge(status={"state": "failure", "statuses": []}), "failure")

    def test_does_not_relabel_external_failure_as_service_outage(self):
        original = copy.deepcopy(self.status)
        effective_status([self.run], self.status, HEAD)
        self.assertEqual(self.status, original)

    def test_merge_command_uses_the_same_exact_head_gate(self):
        root = pathlib.Path(__file__).resolve().parents[1]
        spec = importlib.util.spec_from_file_location("coord", root / '.github/coordination/coord.py')
        coord = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(coord)
        for conclusion, expected in (("success", 0), ("failure", 1)):
            run = {**self.run, "conclusion": conclusion}
            responses = [{"head": {"sha": HEAD}}, {"check_runs": [run], "total_count": 1}, self.status]
            with patch.object(coord, 'get', side_effect=responses), contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(coord.main(['checks', '--pr', '1', '--sha', HEAD]), expected)
        with patch.object(coord, 'get', return_value={"head": {"sha": "b" * 40}}) as get:
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(coord.main(['checks', '--pr', '1', '--sha', HEAD]), 1)
            self.assertEqual(get.call_count, 1)

    def test_direct_tool_import_does_not_shadow_frontier_package(self):
        root = pathlib.Path(__file__).resolve().parents[1]
        result = subprocess.run([sys.executable, '-c',
            "import continuation; print(continuation.summarise_checks([], {'state':'pending'})[0])"],
            cwd=root / 'frontier/tools', capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.strip(), 'pending')

    def test_workflow_preserves_contract(self):
        root = pathlib.Path(__file__).resolve().parents[1]
        workflow = (root / '.github/workflows/test.yml').read_text()
        job = workflow.split('  pre-commit:\n')[1].split('  scope:\n')[0]
        for text in ('github.event.pull_request.head.sha || github.sha',
                     'pre-commit==4.5.1', "config['ci']['skip'] == ['ty']",
                     "'--all-files'", "'--hook-stage', 'pre-commit'", 'check=True'):
            self.assertIn(text, job)
        self.assertNotIn('continue-on-error', job)
        self.assertNotIn('needs: scope', job)


if __name__ == '__main__':
    unittest.main()
