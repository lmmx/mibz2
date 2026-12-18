"""The frozen verdict on synthetic cells (no data of the screen exists when this is written)."""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import score  # noqa: E402


def cell(api, wall=None, cpu=(1.0, 0.99, 1.01), rss=1.0, dmax=0.0):
    wall = wall or api
    m = lambda g, lo, hi: dict(med=g, g=g, lo=lo, hi=hi, wins=8, ref_ms=90, cand_ms=90 * g)  # noqa: E731
    return dict(n=16, api=m(*api), wall=m(*wall), cg=cpu[0], clo=cpu[1], chi=cpu[2],
                rss_ratio=rss, rss_dmed=0.0, rss_dmax=dmax)


FLAT = (1.0, 0.98, 1.02)


class Verdict(unittest.TestCase):
    def grid(self, **over):
        out = {(f, t): cell(FLAT) for f in ("wikidata", "text", "random") for t in (4, 10, 20)}
        out.update(over.get("cells", {}))
        return out

    def test_no_gain_not_established(self):
        self.assertEqual(score.verdict(self.grid())[0], "NOT-ESTABLISHED")

    def test_wikidata_gain_passes(self):
        out = self.grid(cells={("wikidata", 10): cell((0.6, 0.58, 0.62))})
        self.assertEqual(score.verdict(out)[0], "SCREEN-PASS")

    def test_wikidata_loss_at_wall_is_owner_even_with_api_gain(self):
        out = self.grid(cells={("wikidata", 10): cell((0.6, 0.58, 0.62)),
                               ("wikidata", 4): cell(FLAT, wall=(1.04, 1.02, 1.06))})
        self.assertEqual(score.verdict(out)[0], "OWNER")

    def test_text_loss_inside_envelope_passes(self):
        out = self.grid(cells={("wikidata", 10): cell((0.6, 0.58, 0.62)),
                               ("text", 4): cell((1.03, 1.01, 1.05))})
        self.assertEqual(score.verdict(out)[0], "SCREEN-PASS")

    def test_text_loss_outside_envelope_owner(self):
        out = self.grid(cells={("wikidata", 10): cell((0.6, 0.58, 0.62)),
                               ("text", 4): cell((1.08, 1.06, 1.10))})
        self.assertEqual(score.verdict(out)[0], "OWNER")

    def test_secondary_over_ten_percent_owner(self):
        out = self.grid(cells={("wikidata", 10): cell((0.6, 0.58, 0.62)),
                               ("random", 4): cell((1.12, 1.10, 1.14))})
        self.assertEqual(score.verdict(out)[0], "OWNER")

    def test_memory_growth_bounded_accepted_unbounded_weighed(self):
        base = {("wikidata", 10): cell((0.6, 0.58, 0.62))}
        ok = self.grid(cells={**base, ("text", 4): cell(FLAT, rss=1.2, dmax=20.0)})
        self.assertEqual(score.verdict(ok)[0], "SCREEN-PASS")
        big = self.grid(cells={**base, ("text", 4): cell(FLAT, rss=1.2, dmax=80.0)})
        self.assertEqual(score.verdict(big)[0], "WEIGH-MEMORY")


if __name__ == "__main__":
    unittest.main()
