import unittest

from factor import TASKS, OBSERVERS, first_accident, inspect, observations, questions, connect
from ground import Table, film
from verify import cases


class Capability(unittest.TestCase):
    def test_decoders_or_separators(self):
        t = film()
        for ch in OBSERVERS:
            for task in TASKS:
                decoder, pair = connect(t, ch, task)
                if decoder:
                    for x in t.keep:
                        self.assertEqual(decoder[observations(t, x)[ch]], questions(t, x)[task])
                else:
                    x, y = pair
                    self.assertEqual(observations(t, x)[ch], observations(t, y)[ch])
                    self.assertNotEqual(questions(t, x)[task], questions(t, y)[task])
        record = inspect(t)
        self.assertEqual(record["word+9"]["resume"]["conflict"], (13, 14))
        self.assertIn("on_image", record["word+9"]["merged word"])
        self.assertIn("on_image", record["length"]["next byte"])

    def test_accident(self):
        self.assertEqual(first_accident()["block"], "aab")
        self.assertEqual(first_accident()["next_bytes"], [97, 98])
        with self.assertRaisesRegex(ValueError, "second stop"):
            connect(film("loop"), "entry", "merged word")

    def test_landing_reversibility_is_per_table(self):
        # A positive return map on retained rows is bijective, including fixed points.
        for t in cases():
            self.assertEqual({t.entry(x).end for x in t.keep}, t.keep)
        a, b = (Table(c, 0, 2).entry(0) for c in (b"a", b"b"))
        self.assertEqual(a.end, b.end)
        self.assertNotEqual(a.word, b.word)
