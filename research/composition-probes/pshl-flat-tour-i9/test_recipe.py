"""The frozen scorer on synthetic records: verdicts, overlap, disqualification and VOID."""

import json
import random
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import physical as P  # noqa: E402

FOLD = {c[0]: (P.X4 if c[1] == P.WIKI else (1000, 3, 7)) for c in P.CELLS}


def records(
    effect, dq=(), drop=None, fallback=None, rss=None, imc=None, guard=None, guard_ci=False
):
    """Synthetic records for the scorer."""
    rng = random.Random(1)
    out = []
    for a in P.ARMS:
        if a in dq:
            out.append({"kind": "disqualified", "arm": a, "what": ["damaged d01.bz2 seq"]})
    for a in P.ARMS:
        for c in [P.WIKI, *[k for k in P.CORPORA if k != P.WIKI]]:
            out.append(
                {"kind": "exact", "arm": a, "corpus": c, "route": "pool_t10", "ok": a not in dq}
            )
        out.append({"kind": "exact", "arm": a, "corpus": P.WIKI, "route": "seq", "ok": a not in dq})
    for i in range(2 * P.DAMAGED):
        out.append({"kind": "damaged", "input": f"d{i}", "route": "seq", "differ": []})
    for r in range(1, P.ROUNDS + 1):
        for name, *_ in P.CELLS:
            base = 150e6 * (1 + rng.uniform(-0.01, 0.01))
            for a in P.ARMS:
                if a in dq or (drop and (r, name, a) == drop):
                    continue
                f = effect.get(a, 1.0)
                if guard and a == guard[0] and name == guard[1]:
                    f = guard[2] * (1 + (0.2 * rng.uniform(-1, 1) if guard_ci else 0))
                b, n, s = FOLD[name]
                out.append(
                    {
                        "kind": "timed",
                        "round": r,
                        "cell": name,
                        "arm": a,
                        "ns": base * f * (1 + rng.uniform(-0.002, 0.002)),
                        "ticks": 100 * f,
                        "child_cpu_s": 3.0 * f,
                        "hwm_kb": 80000 * ((rss or {}).get(a, 1.0)),
                        "bytes": b,
                        "blocks": n,
                        "fold": s,
                        "warm_fold": s,
                        "fallback": int(fallback == (r, name, a)),
                        "temp": 60.0,
                    }
                )
    for r in range(1, P.IMC_ROUNDS + 1):
        for a in P.ARMS:
            if a not in dq:
                out.append(
                    {
                        "kind": "imc",
                        "round": r,
                        "arm": a,
                        "bytes_per_decode": 2e9 * ((imc or {}).get(a, 1.0)),
                    }
                )
    return out


def score(recs):
    """Score synthetic records in a temporary directory."""
    d = Path(tempfile.mkdtemp())
    (d / "host.json").write_text(json.dumps({"vm": False, "pin": "0" * 40, "model": "i9-10900K"}))
    (d / "records.jsonl").write_text("".join(json.dumps(x) + "\n" for x in recs))
    P.score(d)
    return json.loads((d / "summary.json").read_text()), (d / "outcome.txt").read_text()


class Score(unittest.TestCase):
    """The frozen scorer's verdicts."""

    def test_win_loss_unresolved_and_overlap(self):
        """Verdict classes and the leader comparison."""
        s, text = score(records({"OSF": 0.90, "IFPT": 0.905, "SLF": 0.95, "G32": 1.05, "CF": 1.0}))
        self.assertTrue(text.startswith("VALID"))
        v = s["verdicts"]
        self.assertEqual(v["OSF"], "PAID-WIN")
        self.assertEqual(v["CFPT"], "UNRESOLVED")
        self.assertEqual(v["CF"], "UNRESOLVED")
        self.assertEqual(s["leader"], "OSF")
        self.assertEqual(s["overlap"]["SLF"][0], "BEHIND-LEADER")

    def test_costs(self):
        """A wall win failing a cost is not a paid win."""
        s, _ = score(
            records(
                {"OSF": 0.9, "SLF": 0.9, "IFPT": 0.9},
                rss={"OSF": 1.05},
                imc={"SLF": 1.10},
                guard=("IFPT", "text_t10", 1.05),
            )
        )
        self.assertEqual(s["verdicts"]["OSF"], "WIN-WITH-COST(rss)")
        self.assertEqual(s["verdicts"]["SLF"], "WIN-WITH-COST(imc)")
        self.assertEqual(s["verdicts"]["IFPT"], "WIN-WITH-COST(text_t10)")
        self.assertIsNone(s["leader"])

    def test_short_guards_with_zero_ticks_and_noise(self):
        """Zero tick counts on short guards score; a noisy guard is not charged without evidence."""
        s, text = score(records({"OSF": 0.9}, guard=("OSF", "runs_t10", 1.03), guard_ci=True))
        self.assertTrue(text.startswith("VALID"))
        self.assertEqual(s["verdicts"]["OSF"], "PAID-WIN")
        self.assertIsNone(s["arms"]["OSF"]["runs_t10"]["ticks_ratio"])

    def test_disqualified_arm_is_not_timed(self):
        """A disqualified arm is reported, not scored."""
        s, text = score(records({"OSF": 0.9}, dq=("CFPT",)))
        self.assertTrue(text.startswith("VALID"))
        self.assertEqual(s["verdicts"]["CFPT"], "DISQUALIFIED")

    def test_void(self):
        """An incomplete grid or a pool fallback voids the run."""
        _, text = score(records({}, drop=(3, "wiki_t10", "OSF")))
        self.assertTrue(text.startswith("VOID"))
        _, text = score(records({}, fallback=(2, "wiki_t4", "SLF")))
        self.assertIn("pool fallback", text)


if __name__ == "__main__":
    unittest.main()
