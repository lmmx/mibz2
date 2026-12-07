import json
import unittest
import screen


def samples():
    return [dict(corpus=c, threads=t, round=n, arm=a,
                 wall_ns=1000.0 if a != "cand" else 900.0,
                 rss_kib=100, bytes=2000, sha256="fixture")
            for c, t in screen.CELLS for n in range(screen.ROUNDS) for a in screen.ARMS]


class ScreenTests(unittest.TestCase):
    def test_changed_input_is_rejected(self):
        inputs = json.loads((screen.HERE / "inputs.json").read_text())
        screen.validate_inputs(inputs)
        inputs["text"]["out"] += 1
        with self.assertRaises(screen.InvalidRun):
            screen.validate_inputs(inputs)

    def test_complete_primary_gain(self):
        self.assertEqual(screen.analyse(samples())["verdict"], "TRANSFERS")

    def test_missing_nongaining_primary_never_passes(self):
        rows = [r for r in samples() if (r["corpus"], r["threads"]) != ("text", 12)]
        self.assertEqual(screen.analyse(rows)["verdict"], "VOID")

    def test_small_credible_primary_loss_vetoes(self):
        rows = samples()
        for r in rows:
            if (r["corpus"], r["threads"], r["arm"]) == ("text", 12, "cand"):
                r["wall_ns"] = 1001
        self.assertEqual(screen.analyse(rows)["verdict"], "REGRESSES")

    def test_aa_drift_blocks(self):
        rows = samples()
        for r in rows:
            if r["arm"] == "aa":
                r["wall_ns"] = 1050
        self.assertEqual(screen.analyse(rows)["verdict"], "INCONCLUSIVE")

    def test_invalid_guard_is_not_hidden(self):
        rows = samples()
        for r in rows:
            if r["corpus"] == "random" and r["round"] % 2:
                r["wall_ns"] *= 2
        self.assertEqual(screen.analyse(rows)["verdict"], "INCONCLUSIVE")

    def test_bad_matrix_and_parity(self):
        for mutation in ("duplicate", "zero", "hash"):
            rows = samples()
            if mutation == "duplicate":
                rows.append(dict(rows[0]))
            elif mutation == "zero":
                rows[0]["wall_ns"] = 0
            else:
                rows[0]["sha256"] = "bad"
            self.assertEqual(screen.analyse(rows)["verdict"], "VOID")


if __name__ == "__main__":
    unittest.main()
