"""Hermetic atlas controls; no repository or external calls."""

import copy
import importlib.util
import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("atlas", ROOT / "frontier/tools/permutation_atlas.py")
a = importlib.util.module_from_spec(spec)
spec.loader.exec_module(a)
_f_spec = importlib.util.spec_from_file_location(
    "atlas_test_frontier", ROOT / "frontier/tools/frontier.py"
)
_frontier_mod = importlib.util.module_from_spec(_f_spec)
_f_spec.loader.exec_module(_frontier_mod)
FP = "1" * 64
PIN = "a" * 40
SOURCE = dict(commit=PIN, path="docs/test.md")
GIT_ENV = {
    "GIT_AUTHOR_NAME": "Test Author",
    "GIT_AUTHOR_EMAIL": "test@example.com",
    "GIT_COMMITTER_NAME": "Test Author",
    "GIT_COMMITTER_EMAIL": "test@example.com",
}


class AtlasTests(unittest.TestCase):
    def setUp(self):
        self.catalog = json.loads((ROOT / a.CATALOG).read_text())
        self.target = self.catalog["targets"][0]
        self.price = dict(
            id="p1",
            cell="warm-one",
            baseline=PIN,
            fingerprint=FP,
            source=SOURCE,
            reviewed=True,
            control_constructor_ms=100,
            control_consumer_ms=80,
            consumer_ms=30,
            required_saving_ms=10,
        )
        self.record = dict(
            id="r1",
            price="p1",
            source=SOURCE,
            implementation=PIN,
            constructor_ms=135,
            consumer_ms=30,
            kind="online",
            exact=True,
            reviewed=True,
            guards=True,
            peak_bytes=4096,
            persistent_bytes=2048,
        )

    def run_atlas(self, current=FP, read=lambda *_: True):
        return a.evaluate(self.catalog, current, lambda _: FP, read)[0]

    def test_seed_is_historical(self):
        r = self.run_atlas()
        self.assertEqual(r["state"], "historical")
        self.assertAlmostEqual(r["historical_extra_budget_ms"], 40.11)
        self.assertEqual(r["cells"], [])

    def test_empty_ledger_does_not_suppress_discovery(self):
        rows = a.evaluate(self.catalog, FP, lambda _: FP, lambda *_: True)
        text = "\n".join(a.lines(rows, self.catalog["families"]))
        self.assertIn("Independent discovery/first-baseline research may still be takeable", text)
        self.assertIn("permutation-product-discovery", text)
        self.assertIn("Unpriced receipts", text)
        self.assertNotIn("budget-crossing", text)
        self.assertNotIn("Dormant constructor search", text)

    def test_crossing_uses_actual_consumer_and_required_margin(self):
        self.target["prices"] = [self.price]
        self.target["records"] = [self.record]
        r = self.run_atlas()["cells"][0]
        self.assertEqual(r["constructor_budget_ms"], 140)
        self.assertEqual(r["state"], "budget-crossing")
        self.record["consumer_ms"] = 40
        self.assertEqual(self.run_atlas()["cells"][0]["state"], "not-yet-economic")

    def test_not_economic_preserves_best(self):
        self.target["prices"] = [self.price]
        self.record["constructor_ms"] = 150
        self.target["records"] = [self.record, dict(self.record, id="r2", constructor_ms=160)]
        r = self.run_atlas()["cells"][0]
        self.assertEqual(r["state"], "not-yet-economic")
        self.assertEqual(r["best"]["id"], "r1")

    def test_stale_unknown_no_crossing(self):
        self.target["prices"] = [self.price]
        self.target["records"] = [self.record]
        for fp, state in [("2" * 64, "stale"), (None, "unknown")]:
            r = self.run_atlas(fp)
            self.assertEqual(r["state"], state)
            self.assertEqual(r["cells"], [])

    def test_offline_and_guard_failure_not_online_records(self):
        self.target["prices"] = [self.price]
        self.target["records"] = [
            dict(self.record, kind="offline"),
            dict(self.record, id="r2", guards=False),
        ]
        self.assertIsNone(self.run_atlas()["cells"][0]["best"])

    def test_untrusted_source_price_duplicate_cell(self):
        with self.assertRaises(ValueError):
            self.run_atlas(read=lambda *_: False)
        self.target["prices"] = [self.price, dict(self.price, id="p2")]
        with self.assertRaises(ValueError):
            self.run_atlas()

    def test_lever_stops_attraction_after_attempt(self):
        l = dict(id="upstream", source=SOURCE, state="untried", note="new band primitive")
        self.target["levers"] = [l]
        self.assertEqual(len(self.run_atlas()["novel_levers"]), 1)
        l["state"] = "attempted"
        self.assertEqual(self.run_atlas()["novel_levers"], [])

    def test_reject_bad_measurements(self):
        self.target["prices"] = [dict(self.price, consumer_ms=float("nan"))]
        with self.assertRaises(ValueError):
            self.run_atlas()


def _run_git(repo: Path, *args: str) -> str:
    r = subprocess.run(
        ["git", "-C", str(repo), *args],
        capture_output=True,
        text=True,
        env={**os.environ, **GIT_ENV},
        check=True,
    )
    return r.stdout.strip()


class _RepoFrontier:
    """Minimal frontier adapter targeting one test checkout while recording git calls."""

    def __init__(self, repo: Path):
        self._repo = repo
        self.calls: list[tuple[str, ...]] = []

    def git(self, *args: str) -> tuple[int, str]:
        """Run git in the test checkout and record its argument tuple."""
        self.calls.append(args)
        r = subprocess.run(
            ["git", "-C", str(self._repo), *args],
            capture_output=True,
            text=True,
            env={**os.environ, **GIT_ENV},
        )
        return r.returncode, r.stdout.strip() + ("\n" + r.stderr.strip() if r.returncode else "")

    def performance_input_fingerprint(self, ref: str = "origin/master") -> dict:
        """Compute performance-input fingerprint against the test checkout."""
        orig_repo = _frontier_mod.REPO
        try:
            _frontier_mod.REPO = self._repo
            return _frontier_mod.performance_input_fingerprint(ref)
        finally:
            _frontier_mod.REPO = orig_repo


class ShallowCloneAtlasTests(unittest.TestCase):
    """Verify shallow-clone commit fetching and fail-closed behaviour in format_atlas."""

    def setUp(self):
        """Create a bare remote with reachable-SHA fetch enabled and a multi-commit history."""
        self._td = tempfile.TemporaryDirectory(prefix="atlas-shallow-")
        self.tmp = Path(self._td.name)
        self.remote = self.tmp / "origin.git"
        self.remote.mkdir()
        _run_git(self.remote, "init", "--bare", "-b", "master")
        _run_git(self.remote, "config", "uploadpack.allowReachableSHA1InWant", "true")

        self.seed = self.tmp / "seed"
        _run_git(self.tmp, "clone", f"file://{self.remote}", str(self.seed))
        _run_git(self.seed, "checkout", "-B", "master")

        (self.seed / "src").mkdir()
        (self.seed / "src/lib.rs").write_text("pub fn decode() {}\n", encoding="utf-8")
        (self.seed / "docs").mkdir()
        (self.seed / "docs/evidence.md").write_text("historical evidence\n", encoding="utf-8")
        (self.seed / "frontier/deltas").mkdir(parents=True)
        (self.seed / "frontier/deltas/family.md").write_text("family note\n", encoding="utf-8")
        _run_git(self.seed, "add", ".")
        _run_git(self.seed, "commit", "-m", "initial evidence and performance inputs")
        self.old_pin = _run_git(self.seed, "rev-parse", "HEAD")

        (self.seed / "README.md").write_text("baseline commit\n", encoding="utf-8")
        _run_git(self.seed, "add", "README.md")
        _run_git(self.seed, "commit", "-m", "separate pre-window baseline commit")
        self.baseline_pin = _run_git(self.seed, "rev-parse", "HEAD")
        self.baseline_fp = _RepoFrontier(self.seed).performance_input_fingerprint(
            self.baseline_pin
        )["full_sha256"]

        for i in range(1, 4):
            (self.seed / "README.md").write_text(f"step {i}\n", encoding="utf-8")
            _run_git(self.seed, "add", "README.md")
            _run_git(self.seed, "commit", "-m", f"advance history {i}")

        self._write_catalog(
            self._catalog_for(self.old_pin, "docs/evidence.md", self.baseline_pin, self.baseline_fp)
        )

    def tearDown(self):
        """Remove temporary git repositories."""
        self._td.cleanup()

    def _catalog_for(
        self, commit: str, path: str, baseline: str | None = None, fp: str | None = None
    ) -> dict:
        prices = []
        if baseline and fp:
            prices.append(
                dict(
                    id="p1",
                    cell="warm-one",
                    baseline=baseline,
                    fingerprint=fp,
                    source=dict(commit=commit, path=path),
                    reviewed=True,
                    control_constructor_ms=100,
                    control_consumer_ms=80,
                    consumer_ms=30,
                    required_saving_ms=10,
                )
            )
        return dict(
            schema=1,
            targets=[
                dict(
                    id="f1a",
                    title="Short reused-word labelled first-return map",
                    contract="F1a",
                    related_family="labelled-contraction",
                    historical=dict(
                        context="test",
                        source=dict(commit=commit, path=path),
                        control_consumer_ms=80.21,
                        consumer_ms=40.1,
                        visits=100,
                        representation_kib_per_block=10.0,
                        offline_build_ms=100.0,
                    ),
                    scope_note="test scope",
                    prices=prices,
                    records=[],
                    levers=[],
                )
            ],
            families=[
                dict(
                    id="labelled-contraction",
                    source=dict(commit=commit, path="frontier/deltas/family.md"),
                    note="scoped family note",
                )
            ],
        )

    def _write_catalog(self, catalog: dict) -> None:
        cat_path = self.seed / a.CATALOG
        cat_path.parent.mkdir(parents=True, exist_ok=True)
        cat_path.write_text(json.dumps(catalog, indent=2) + "\n", encoding="utf-8")
        _run_git(self.seed, "add", a.CATALOG)
        _run_git(self.seed, "commit", "-m", "update atlas catalog")
        _run_git(self.seed, "push", "-u", "origin", "master")

    def _clone(self, name: str, shallow_depth: int | None = None) -> Path:
        dst = self.tmp / name
        cmd = ["clone", "--branch", "master", "--single-branch"]
        if shallow_depth is not None:
            cmd += ["--depth", str(shallow_depth)]
        cmd += [f"file://{self.remote}", str(dst)]
        _run_git(self.tmp, *cmd)
        return dst

    def test_shallow_clone_fetches_pre_window_evidence_and_baseline_fingerprint(self):
        """Shallow clone fetches reachable pre-window evidence and baseline pins once each."""
        full_repo = self._clone("full")
        shallow_repo = self._clone("shallow", shallow_depth=2)
        self.assertEqual(_run_git(shallow_repo, "rev-parse", "--is-shallow-repository"), "true")
        for pin in (self.old_pin, self.baseline_pin):
            before_rc, _ = _RepoFrontier(shallow_repo).git("cat-file", "-e", f"{pin}^{{commit}}")
            self.assertNotEqual(before_rc, 0)
        head_before = _run_git(shallow_repo, "rev-parse", "origin/master")

        full_proxy = _RepoFrontier(full_repo)
        shallow_proxy = _RepoFrontier(shallow_repo)
        full_out = a.format_atlas(full_proxy)
        shallow_out = a.format_atlas(shallow_proxy)

        self.assertEqual(shallow_out, full_out)
        rendered = "\n".join(shallow_out)
        self.assertIn("CURRENT", rendered)
        self.assertIn("ideal total C budget 140.00 ms", rendered)
        self.assertNotIn("UNKNOWN", rendered)

        shallow_fetches = [c for c in shallow_proxy.calls if c and c[0] == "fetch"]
        self.assertEqual(
            shallow_fetches,
            [
                (
                    "fetch",
                    "-q",
                    "--depth",
                    "1",
                    "--no-tags",
                    "--no-write-fetch-head",
                    "origin",
                    self.old_pin,
                ),
                (
                    "fetch",
                    "-q",
                    "--depth",
                    "1",
                    "--no-tags",
                    "--no-write-fetch-head",
                    "origin",
                    self.baseline_pin,
                ),
            ],
        )
        self.assertEqual([c for c in full_proxy.calls if c and c[0] == "fetch"], [])
        self.assertEqual(_run_git(shallow_repo, "rev-parse", "origin/master"), head_before)
        self.assertEqual(_run_git(shallow_repo, "status", "--porcelain"), "")
        self.assertEqual(_run_git(shallow_repo, "rev-parse", "--is-shallow-repository"), "true")
        self.assertGreaterEqual(
            int(_run_git(shallow_repo, "rev-list", "--count", "origin/master")), 2
        )

    def test_shallow_clone_missing_pin_stays_unknown_and_memoised(self):
        """An absent commit on origin fails closed as UNKNOWN after a single memoised attempt."""
        missing = "0" * 40
        self._write_catalog(self._catalog_for(missing, "docs/evidence.md"))
        shallow_repo = self._clone("shallow-missing", shallow_depth=2)
        proxy = _RepoFrontier(shallow_repo)
        rendered = "\n".join(a.format_atlas(proxy))
        self.assertIn("UNKNOWN: unverified evidence 00000000:docs/evidence.md", rendered)
        fetches = [c for c in proxy.calls if c and c[0] == "fetch"]
        self.assertEqual(
            fetches,
            [
                (
                    "fetch",
                    "-q",
                    "--depth",
                    "1",
                    "--no-tags",
                    "--no-write-fetch-head",
                    "origin",
                    missing,
                )
            ],
        )

    def test_full_clone_missing_pin_never_fetches_shallow(self):
        """A full clone never invokes git fetch --depth 1 when a pin is absent."""
        missing = "0" * 40
        self._write_catalog(self._catalog_for(missing, "docs/evidence.md"))
        full_repo = self._clone("full-missing")
        self.assertEqual(_run_git(full_repo, "rev-parse", "--is-shallow-repository"), "false")
        proxy = _RepoFrontier(full_repo)
        rendered = "\n".join(a.format_atlas(proxy))
        self.assertIn("UNKNOWN: unverified evidence 00000000:docs/evidence.md", rendered)
        self.assertEqual([c for c in proxy.calls if c and c[0] == "fetch"], [])
        self.assertEqual(_run_git(full_repo, "rev-parse", "--is-shallow-repository"), "false")

    def test_shallow_clone_fetched_commit_missing_path_stays_unknown(self):
        """A reachable commit missing the referenced path still fails closed as UNKNOWN."""
        self._write_catalog(self._catalog_for(self.old_pin, "docs/missing.md"))
        shallow_repo = self._clone("shallow-missing-path", shallow_depth=2)
        proxy = _RepoFrontier(shallow_repo)
        rendered = "\n".join(a.format_atlas(proxy))
        self.assertIn(f"UNKNOWN: unverified evidence {self.old_pin[:8]}:docs/missing.md", rendered)


if __name__ == "__main__":
    unittest.main()
