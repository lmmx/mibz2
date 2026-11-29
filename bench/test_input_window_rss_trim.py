"""Unit tests for bench/input_window_rss_trim.py's frozen C6 scoring and source checks."""

from __future__ import annotations

from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))

import input_window_rss_trim as iwt  # noqa: E402

CAND = "/tmp/cand-ab"
REFS = {
    name: {"out": 1000, "sha256": "x", "hash": "h"} for name in ("wikidata", *iwt.GUARD_CORPORA)
}


def rows_for(ratios=None, rss=None, rounds=iwt.ROUNDS, cells=iwt.CELLS, jitter=0.004):
    """Synthetic paired rows: default PASS RSS on wikidata/1 (0.45) and wikidata/8 (0.68)."""
    ratios, rss = ratios or {}, rss or {}
    default_rss = {"wikidata/1": 0.45, "wikidata/8": 0.68, "wikidata/1-seq": 0.65}
    out = []
    for label, corpus, k, ab_arm in cells:
        cell_rss = rss.get(label, default_rss.get(label, 0.90))
        cell_wall = ratios.get(label, 1.0)
        for r in range(rounds):
            base = 1.0 + jitter * ((r * 7) % 5 - 2)
            cand = base * cell_wall * (1 + jitter * (-1) ** (r // 2) / 4)
            arms = [
                (ab_arm, base, 100_000),
                (f"{ab_arm}@{CAND}", cand, 100_000 * cell_rss),
            ]
            if r % 2:
                arms.reverse()
            for arm, wall, kib in arms:
                out.append(
                    {
                        "arm": arm,
                        "corpus": corpus,
                        "threads": k,
                        "round": r,
                        "wall": wall,
                        "rss_kb": kib,
                        "out": 1000,
                        "hash": "h",
                        "err": "",
                    }
                )
    return out


class Score(unittest.TestCase):
    def verdict(self, **kw):
        return iwt.score(rows_for(**kw), REFS, cand_exe=CAND)

    def test_pass_on_frozen_rss_gain_and_neutral_wall(self):
        s = self.verdict()
        self.assertEqual(s["verdict"], "PASS", s["findings"])
        self.assertEqual(len(s["cells"]), 18)
        self.assertEqual(s["primary_slower_beyond_noise"], [])

    def test_stop_on_wikidata_1w_rss_miss(self):
        s = self.verdict(rss={"wikidata/1": 0.56})
        self.assertEqual(s["verdict"], "STOP")
        self.assertTrue(any("clause 1" in f for f in s["findings"]))

    def test_stop_on_wikidata_8w_rss_miss(self):
        s = self.verdict(rss={"wikidata/8": 0.76})
        self.assertEqual(s["verdict"], "STOP")
        self.assertTrue(any("clause 2" in f for f in s["findings"]))

    def test_stop_on_any_cell_rss_growth_above_five_percent(self):
        ok = self.verdict(rss={"pattern/8": 1.04})
        self.assertEqual(ok["verdict"], "PASS", ok["findings"])
        bad = self.verdict(rss={"pattern/8": 1.06})
        self.assertEqual(bad["verdict"], "STOP")
        self.assertTrue(any("clause 3: pattern/8" in f for f in bad["findings"]))

    def test_primary_wall_beyond_noise_is_one_policy_rerun(self):
        for label in ("wikidata/8", "wikidata/1-seq", "text/1"):
            for ratio in (1.015, 1.03):
                s = self.verdict(ratios={label: ratio})
                self.assertEqual(s["verdict"], "RERUN", (label, ratio, s["findings"]))
                self.assertTrue(any(f"clause 4a: {label}" in f for f in s["findings"]))
                self.assertTrue(any(label in x for x in s["primary_slower_beyond_noise"]))
        ok = self.verdict(ratios={"wikidata/8": 0.99})
        self.assertEqual(ok["verdict"], "PASS", ok["findings"])

    def test_primary_flag_with_another_miss_stops(self):
        s = self.verdict(ratios={"wikidata/8": 1.015}, rss={"wikidata/1": 0.56})
        self.assertEqual(s["verdict"], "STOP")
        self.assertTrue(any("clause 1" in f for f in s["findings"]))

    def test_stop_on_secondary_wall_regression_above_two_percent(self):
        ok = self.verdict(ratios={"records/8": 1.015})
        self.assertEqual(ok["verdict"], "PASS", ok["findings"])
        bad = self.verdict(ratios={"records/8": 1.03})
        self.assertEqual(bad["verdict"], "STOP")
        self.assertTrue(any("clause 4b: records/8" in f for f in bad["findings"]))

    def test_secondary_wall_point_above_five_percent_stops(self):
        bad = self.verdict(ratios={"runs/1": 1.055})
        self.assertEqual(bad["verdict"], "STOP")
        self.assertTrue(any("clause 5: runs/1" in f for f in bad["findings"]))
        ok = self.verdict(ratios={"runs/1": 1.015})
        self.assertEqual(ok["verdict"], "PASS", ok["findings"])
        self.assertTrue(any(x.startswith("runs/1") for x in ok["secondary_slower_points"]))

    def test_void_on_incomplete_duplicate_or_mismatch(self):
        rows = rows_for()
        with self.assertRaises(iwt.InvalidRun):
            iwt.score(rows[:-1], REFS, cand_exe=CAND)
        with self.assertRaises(iwt.InvalidRun):
            iwt.score(rows + rows[:1], REFS, cand_exe=CAND)
        bad = [dict(r) for r in rows]
        bad[5]["hash"] = "other"
        with self.assertRaises(iwt.InvalidRun):
            iwt.score(bad, REFS, cand_exe=CAND)
        foreign = [dict(r) for r in rows]
        foreign[1]["arm"] = "mibz2-workers-lazy@/elsewhere"
        with self.assertRaises(iwt.InvalidRun):
            iwt.score(foreign, REFS, cand_exe=CAND)


class Source(unittest.TestCase):
    def repo(self):
        tmp = Path(tempfile.mkdtemp())

        def git(*a):
            return subprocess.run(
                ["git", "-c", "user.name=t", "-c", "user.email=t@t", *a],
                cwd=tmp,
                check=True,
                capture_output=True,
                text=True,
            ).stdout.strip()

        git("init", "-q")
        (tmp / "src").mkdir(parents=True)
        (tmp / "src/read.rs").write_text(
            "const CHUNK: usize = 4 << 20;\nconst COMPACT: usize = 4 << 20;\n"
        )
        (tmp / "src/parallel.rs").write_text("pub(crate) const COMPACT: usize = 4 << 20;\n")
        (tmp / "src/stream.rs").write_text("const LOOKAHEAD: usize = 2 << 20;\n")
        (tmp / "src/trace.rs").write_text(
            "pub const LOOKAHEAD: usize = 2 << 20;\npub const CHUNK: usize = 4 << 20;\n"
        )
        (tmp / "src/lib.rs").write_text("pub fn ok() {}\n")
        (tmp / "Cargo.toml").write_text('[package]\nname = "mibz2"\n')
        git("add", "-A")
        git("commit", "-qm", "base")
        return tmp, git, git("rev-parse", "HEAD")

    def apply_trimmed(self, tmp: Path):
        (tmp / "src/read.rs").write_text(
            "const CHUNK: usize = 512 << 10;\nconst COMPACT: usize = 512 << 10;\n"
        )
        (tmp / "src/parallel.rs").write_text("pub(crate) const COMPACT: usize = 512 << 10;\n")
        (tmp / "src/stream.rs").write_text("const LOOKAHEAD: usize = 1 << 20;\n")
        (tmp / "src/trace.rs").write_text(
            "pub const LOOKAHEAD: usize = 1 << 20;\npub const CHUNK: usize = 512 << 10;\n"
        )

    def test_accepts_exact_four_candidate_files_and_constants(self):
        tmp, git, base = self.repo()
        self.apply_trimmed(tmp)
        (tmp / "bench").mkdir()
        (tmp / "bench/x.py").write_text("recipe\n")
        git("add", "-A")
        git("commit", "-qm", "cand")
        info = iwt.check_source(tmp, base)
        self.assertEqual(info["decoder_diff"], sorted(iwt.CANDIDATE_FILES))
        self.assertEqual(len(info["constants_checked"]), len(iwt.EXPECTED_CONSTANTS))

    def test_refuses_extra_decoder_file_or_untrimmed_constant(self):
        tmp, git, base = self.repo()
        self.apply_trimmed(tmp)
        (tmp / "src/lib.rs").write_text("pub fn changed() {}\n")
        git("add", "-A")
        git("commit", "-qm", "extra")
        with self.assertRaises(iwt.InvalidRun):
            iwt.check_source(tmp, base)

        tmp2, git2, base2 = self.repo()
        self.apply_trimmed(tmp2)
        (tmp2 / "src/stream.rs").write_text("const LOOKAHEAD: usize = 2 << 20;\n// comment\n")
        git2("add", "-A")
        git2("commit", "-qm", "bad-const")
        with self.assertRaises(iwt.InvalidRun):
            iwt.check_source(tmp2, base2)

    def test_shallow_checkout_fetches_base_and_skips_ancestry(self):
        src, git, base = self.repo()
        self.apply_trimmed(src)
        git("add", "-A")
        git("commit", "-qm", "cand")
        git("config", "uploadpack.allowAnySHA1InWant", "true")
        dst = Path(tempfile.mkdtemp()) / "clone"
        subprocess.run(
            ["git", "clone", "-q", "--depth", "1", f"file://{src}", str(dst)],
            check=True,
            capture_output=True,
        )
        info = iwt.check_source(dst, base)
        self.assertTrue(info["shallow"])
        self.assertIsNone(info["ancestry_checked"])
        self.assertEqual(info["decoder_diff"], sorted(iwt.CANDIDATE_FILES))
        with self.assertRaises(iwt.InvalidRun):
            iwt.check_source(dst, "0" * 40)

    def test_refuses_dirty_tree(self):
        tmp, git, base = self.repo()
        (tmp / "src/lib.rs").write_text("dirty\n")
        with self.assertRaises(iwt.InvalidRun):
            iwt.check_source(tmp, base)


class Registration(unittest.TestCase):
    def test_constants_match_the_registration(self):
        text = iwt.REGISTRATION.read_text(encoding="utf-8")
        self.assertIn(iwt.BASE, text)
        self.assertIn("16 paired rounds", text)
        self.assertIn("<= 0.550", text)
        self.assertIn("<= 0.750", text)
        self.assertIn("< 0.900", text)
        self.assertIn("<= 1.050", text)
        self.assertIn("<= 1.020", text)
        self.assertEqual(iwt.ROUNDS, 16)
        self.assertEqual(iwt.WIKIDATA_PAR_COUNTS, (6, 8, 10, 12))
        self.assertEqual(iwt.GUARD_COUNTS, (1, 8))
        self.assertEqual(len(iwt.CELLS), 18)


if __name__ == "__main__":
    unittest.main()
