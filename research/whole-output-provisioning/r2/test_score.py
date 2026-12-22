#!/usr/bin/env python3
"""The scorer on made rows: each verdict, and every way a run can be void."""

import contextlib
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import score as s  # noqa: E402


def rows(corpora, ratio, forced=None, **over):
    out = []
    for i in range(s.ROUNDS):
        for c in corpora:
            digest, size, big = s.KNOWN[c]
            for a in (s.PLAIN, s.ASK):
                q = (ratio.get(c, 1.0) if a == s.ASK else 1.0) * (
                    1 + 0.002 * ((i * 5 + len(a)) % 3)
                )
                ask = a == s.ASK
                r = dict(
                    round=i, corpus=c, arm=a, threads=10, api_s=0.2 * q, wall=0.3 * q, cpu=2 * q
                )
                r |= dict(rss_kb=900_000, hash=digest, out=size, used_direct=True, asked=ask)
                r |= dict(
                    forced_workers=forced, provision_failed=0, provision_errno=0, thp="madvise"
                )
                r |= dict(provision_bytes=size - 4096 if ask and big else 0, anon_huge_kib=0)
                r |= dict(call_user_s=1.0, call_sys_s=0.3, call_minflt=200_000)
                r |= {k: v(r) if callable(v) else v for k, v in over.items()}
                out.append(r)
    return out


def run(d, j=None):
    j = j if j is not None else rows([s.X4, s.DISTINCT], {})
    with tempfile.TemporaryDirectory() as t:
        for n, v in (("d", d), ("j", j)):
            Path(t, n).write_text("".join(json.dumps(r) + "\n" for r in v))
        sys.argv = ["score.py", "judge", f"{t}/d", f"{t}/j"]
        buf, code = io.StringIO(), 0
        with contextlib.redirect_stdout(buf):
            try:
                s.main()
            except SystemExit as e:
                code = e.code
    return code, buf.getvalue().splitlines()[0]


GAIN = {s.X4: 0.96, s.DISTINCT: 0.96}


class Judge(unittest.TestCase):
    def word(self, ratio, want, **over):
        self.assertEqual(run(rows(s.ORDER, ratio, **over)), (0, f"VERDICT: {want}"))

    def void(self, d, j=None):
        code, line = run(d, j)
        self.assertEqual(code, 2)
        self.assertTrue(line.startswith("VOID"), line)

    def test_verdicts(self):
        self.word(GAIN, "GAIN")
        self.word({}, "NOT ESTABLISHED")
        self.word({s.X4: 1.02}, "SLOWER")
        self.word({s.X4: 0.96, s.DISTINCT: 1.02}, "SLOWER")
        self.word({s.X4: 0.96}, "GAIN WITH GUARDS")
        self.word(GAIN | {"text": 1.06}, "GAIN WITH GUARDS")
        self.word(GAIN | {"random": 1.07}, "GAIN WITH GUARDS")
        self.word(GAIN, "GAIN WITH GUARDS", rss_kb=lambda r: 900_000 + 20_000 * r["asked"])

    def test_void(self):
        def one(**kw):
            d = rows(s.ORDER, GAIN)
            i = next(i for i, r in enumerate(d) if r["asked"] and r["corpus"] == s.X4)
            d[i] |= kw
            return d

        for kw in (
            dict(err="exit 1"),
            dict(hash="0"),
            dict(out=1),
            dict(used_direct=False),
            dict(forced_workers=4),
            dict(asked=False),
            dict(provision_failed=1),
            dict(provision_bytes=0),
            dict(api_s=0),
            dict(threads=4),
            dict(thp="unknown"),
            dict(thp="always"),
            dict(termination="timeout"),
            dict(round=0, arm=s.PLAIN, asked=False, provision_bytes=0),
        ):
            with self.subTest(kw):
                self.void(one(**kw))
        self.void(rows(s.ORDER, GAIN)[:-1])
        self.void(rows(s.ORDER, GAIN), rows([s.X4], {}))


if __name__ == "__main__":
    unittest.main()
