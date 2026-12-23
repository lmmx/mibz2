"""bench/spell_long_fresh.py's frozen verdict: TRANSFERS, REVERSES, NO TRANSFER and VOID."""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import spell_long_fresh as s  # noqa: E402

LONG = "mibz2-whole@/w/long/ab"


def rows(
    scale: dict[str, float], rounds: int = 12, jitter: float = 0.004, over: dict | None = None
) -> list[dict]:
    out = []
    for i in range(rounds):
        wob = jitter * (1 if i % 2 else -1)
        for corpus in s.CORPORA:
            base = {"wikidata-x4": 0.42, "wikidata-distinct": 1.3, "wikidata": 0.105}[corpus]
            for arm, w in (
                (s.ARM, base * (1 + wob)),
                (LONG, base * scale.get(corpus, 1.0) * (1 - wob / 2)),
            ):
                r = {
                    "round": i,
                    "corpus": corpus,
                    "threads": 10,
                    "arm": arm,
                    "wall": w,
                    "rss_kb": 900_000,
                    "out": 838_800_784,
                    "hash": f"h-{corpus}",
                    "err": "",
                }
                r.update((over or {}).get((i, corpus, arm), {}))
                out.append(r)
    return out


class Verdict(unittest.TestCase):
    def test_transfers(self):
        j = s.judge(rows({"wikidata-x4": 0.96}), 10, 12)
        self.assertEqual(j["verdict"], "TRANSFERS", s.report(j))

    def test_reverses(self):
        self.assertEqual(s.judge(rows({"wikidata-x4": 1.04}), 10, 12)["verdict"], "REVERSES")

    def test_null(self):
        self.assertEqual(s.judge(rows({}, jitter=0.03), 10, 12)["verdict"], "NO TRANSFER")

    def test_distinct_never_decides(self):
        j = s.judge(rows({"wikidata-distinct": 0.9}, jitter=0.03), 10, 12)
        self.assertEqual(j["verdict"], "NO TRANSFER")
        self.assertEqual(j["cells"]["wikidata-distinct"]["class"], "TRANSFERS")

    def test_void_on_parity(self):
        r = rows({"wikidata-x4": 0.96}, over={(3, "wikidata-x4", LONG): {"hash": "other"}})
        self.assertEqual(s.judge(r, 10, 12)["verdict"], "VOID")

    def test_void_on_error_or_short(self):
        r = rows({"wikidata-x4": 0.96}, over={(3, "wikidata", s.ARM): {"err": "boom"}})
        self.assertEqual(s.judge(r, 10, 12)["verdict"], "VOID")
        self.assertEqual(s.judge(rows({"wikidata-x4": 0.96}, rounds=10), 10, 12)["verdict"], "VOID")


def dis(**fns: str) -> str:
    out = []
    for i, (name, body) in enumerate(fns.items()):
        out.append(f"{i:016x} <{name}>:")
        out += [f"  {i:x}0:\t{line}" for line in body.splitlines()]
    return "\n".join(out)


W = s.WRITER
COMMON = {"mibz2::rle::find_runs_avx2": "vpcmpeqb %ymm0,%ymm1,%ymm2\ntzcnt %eax,%eax"}


class MachineCode(unittest.TestCase):
    def test_parity_confirmed(self):
        d = dis(**COMMON)
        g = dis(**COMMON, **{W: "vmovdqu (%rsi),%ymm0\nvmovdqu %ymm0,(%rdi)"})
        self.assertEqual(s.machine_code(d, g), [])

    def test_writer_without_avx2_is_not_confirmed(self):
        d = dis(**COMMON)
        g = dis(**COMMON, **{W: "movq (%rsi),%rax\nmovq %rax,(%rdi)"})
        self.assertIn("no AVX2", " ".join(s.machine_code(d, g)))

    def test_missing_writer_or_extension_mismatch_is_not_confirmed(self):
        d = dis(**COMMON)
        self.assertIn("no " + W, " ".join(s.machine_code(d, dis(**COMMON))))
        g = dis(
            **{"mibz2::rle::find_runs_avx2": "pcmpeqb %xmm0,%xmm1"}, **{W: "vmovdqu %ymm0,(%rdi)"}
        )
        p = " ".join(s.machine_code(d, g))
        self.assertIn("bmi1 is used in the default build's mibz2 code only", p)


if __name__ == "__main__":
    unittest.main()
