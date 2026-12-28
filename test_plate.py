from xml.etree import ElementTree as ET
import unittest

from cuts import score
from plate import frames, svg


class Projection(unittest.TestCase):
    def test_frame_identity(self):
        for x in [13, 14]:
            s = score(x)
            plan = frames(s)
            animated = ET.fromstring(svg(s, moving=True))
            self.assertEqual(len(animated) - 1, len(plan))
            for i, state in enumerate(plan):
                root = ET.fromstring(svg(s, at=i))
                self.assertFalse(''.join(root.itertext()))
                for j, channel in enumerate(["top", "bottom"], 1):
                    track = root[j]
                    self.assertEqual(ET.tostring(track), ET.tostring(animated[i+1][j]))
                    rows = [int(m.get("data-row")) for m in track.findall(".//*[@data-row]")]
                    letters = track.findall(".//*[@data-byte]")
                    self.assertEqual(rows, s["rows"])
                    self.assertEqual([int(m.get("data-byte")) for m in letters],
                                     s["tokens"][:state[channel]])
                    self.assertEqual([int(m.get("data-from")) for m in letters],
                                     rows[:state[channel]])
