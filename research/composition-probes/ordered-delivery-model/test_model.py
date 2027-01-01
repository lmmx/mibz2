"""Property tests with published service vectors and live-format traces."""
import copy
from dataclasses import replace
import gzip
import json
from pathlib import Path
import unittest

from events import parse
from fixtures import DATA, sha
from history import physical, packet
from model import replay, change
from score import direction, paired


class Replay(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.x = physical("D")[0]("wikidata")

    def test_single_block(self):
        b = self.x[1]
        self.assertAlmostEqual(replay([b],6,10)["wall"], b.scan + b.work + b.call)

    def test_cpu_conservation(self):
        for cores in [1,2,4,10]:
            result = replay(self.x,6,cores,detail=True)
            area = result["integral"]
            demand = sum(b.scan + b.work + b.call for b in self.x)
            self.assertAlmostEqual(area["cpu"],demand)
            self.assertAlmostEqual(sum(result["path"].values()),result["wall"])
            self.assertAlmostEqual(area["workers"] + area["idle"] + area["parked"],
                                   6*result["wall"])
            self.assertGreaterEqual(result["wall"] * cores + 1e-7,demand)
            if cores == 1:
                self.assertAlmostEqual(result["wall"], demand)
                self.assertGreater(area["runnable"],0)
            if cores == 10:
                self.assertEqual(area["runnable"],0)

    def test_take_releases_credit_before_copy_finishes(self):
        result = replay(self.x[:20],1,4,slots=1,detail=True)
        ev = result["events"]
        for i, (a,b) in enumerate(zip(ev,ev[1:])):
            self.assertEqual(a["take"],b["scan"])
            self.assertLessEqual(b["scan"],a["end"])
            self.assertGreaterEqual(b["take"],a["end"])
        self.assertGreater(result["integral"]["slot"],0)

    def test_head_of_line_and_bytes(self):
        result = replay(change(self.x[:60],"straggler"),6,10,cap=1,detail=True)
        self.assertGreater(result["integral"]["hol"],0)
        self.assertGreater(result["integral"]["byte"],0)
        self.assertLessEqual(result["peak"]["window"],24)
        for i,e in enumerate(result["events"]):
            self.assertLessEqual(e["scan"],e["issue"])
            self.assertLessEqual(e["issue"],e["start"])
            self.assertLessEqual(e["start"],e["ready"])
            self.assertLessEqual(e["ready"],e["take"])
            self.assertLessEqual(e["take"],e["end"])
            if i:
                self.assertLessEqual(result["events"][i-1]["end"],e["take"])
        self.assertAlmostEqual(result["integral"]["bytes"],
            sum((e["take"]-e["ready"])*b.size for e,b in zip(result["events"],self.x)))

    def test_reschedule(self):
        s = replay(self.x,2,4,detail=True)
        t = replay([replace(b,work=b.work*.8) for b in self.x],2,4,detail=True)
        self.assertLess(t["events"][-1]["issue"],s["events"][-1]["issue"])
        self.assertLess(t["wall"],s["wall"])

    def test_invalid(self):
        with self.assertRaises(ValueError):
            replay(self.x,4,2,slots=3)
        with self.assertRaises(ValueError):
            replay([replace(self.x[0],work=float("nan"))],2,4)
        with self.assertRaises(ValueError):
            replay([replace(self.x[0],chunk=1)],2,4)

    def test_masked_packet(self):
        for layout,gain in zip("DJ",(.1039386,.3399658)):
            r = packet(layout)["changes"]
            self.assertAlmostEqual(r["packet"]["gain"],gain,places=5)
            self.assertLess(r["packet"]["percent"],1)
            self.assertGreater(r["packet"]["add_gain"],4)
            self.assertGreater(r["scan"]["gain"],r["packet"]["gain"])


class Evidence(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        with gzip.open(DATA / "train.jsonl.gz","rt") as f:
            cls.row = next(r for r in map(json.loads,f) if "events" in r)
        cls.spans = json.loads((DATA / "shapes.json").read_text())[cls.row["name"]]["blocks"]

    def test_clock_ledger(self):
        b,feed,m = parse(self.row,self.spans)
        self.assertEqual(len(feed),2)
        self.assertEqual(len(b),self.row["reads"])
        self.assertAlmostEqual(m["head"]+m["delivery"],
                               (next(int(line.split()[3]) for line in reversed(self.row["events"])
                                     if " ReadWait " in line) -
                                next(int(line.split()[3]) for line in self.row["events"]
                                     if " ReadWait " in line))/1e6)
        out = replay(b,self.row["w"],4,feed=feed)
        self.assertGreater(out["integral"]["input_wait"],0)

    def test_missing_and_corrupt_event(self):
        for mode in ("deleted","bytes","time"):
            row = copy.deepcopy(self.row)
            marks = row["events"]
            i = next(i for i,s in enumerate(marks) if " Ready " in s)
            if mode == "deleted":
                marks.pop(i)
            else:
                fields = marks[i].split()
                fields[6 if mode == "bytes" else 3] = "0"
                marks[i] = " ".join(fields)
            with self.assertRaises(AssertionError):
                parse(row,self.spans)

    def test_frozen_predictions(self):
        data = Path("forecast.json").read_bytes()
        self.assertEqual(sha(data),"8ca39a4a4baab65a854e4ac2b23fc783d1203f67decc9348ec80e3bf6f2f19bd")
        self.assertEqual(sum(map(len,json.loads(data).values())),42)

    def test_scoring(self):
        self.assertEqual(direction(.97),"level")
        self.assertEqual(direction(1.03),"level")
        self.assertEqual(direction(1.031),"slower")
        self.assertEqual(paired([2,1],[1,2]),[2,.5])
        with self.assertRaises(ValueError):
            paired([2,1],[1])


if __name__ == "__main__":
    unittest.main()
