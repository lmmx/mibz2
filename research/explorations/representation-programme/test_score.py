from pathlib import Path
import tempfile
import unittest

from score import ARMS, EXACT, score


class Gate(unittest.TestCase):
    def test_grid(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            for b in ("default", "jcc32"):
                (root / f"{b}.check").write_text(EXACT+"\n")
                path = root / f"{b}.tsv"
                with path.open("w") as f:
                    f.write("round\tslot\tarm\tns\n")
                    for t in range(14):
                        order = ARMS[t//2:] + ARMS[:t//2]
                        for slot, arm in enumerate(order if t%2 == 0 else order[::-1]):
                            n = {"parent":100, "front_parent":200, "A":99, "Q":100,
                                 "M":99 if b=="default" else 101, "W":300, "D":150}[arm]
                            f.write(f"{t}\t{slot}\t{arm}\t{n}\n")
            self.assertEqual([v["gate"] for v in score(root).values()],
                             ["PASS","STOP","STOP","STOP","PASS"])
            full = path.read_text()
            for bad in (full[:-14], full.replace("parent", "Q", 1),
                        full.replace("100\n", "0\n", 1), full + full):
                path.write_text(bad)
                with self.assertRaises(ValueError):
                    score(root)
            path.write_text(full)
            (root / "default.check").write_text("exact blocks=232")
            with self.assertRaises(ValueError):
                score(root)
