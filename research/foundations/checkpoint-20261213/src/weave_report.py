"""Aggregate independent eight-byte destination ranks on the actual file alignment."""

from collections import Counter, defaultdict
import csv, sys


def rank(path):
    sums = defaultdict(Counter)
    last = {}
    seen = defaultdict(set)
    for d in csv.DictReader(open(path)):
        r = {k: int(v) for k, v in d.items()}
        k = r["w"]
        a = r["start"]
        b = a + r["bytes"] - 1
        lo = a // 8
        hi = b // 8
        assert hi - lo + 1 == r["words"]
        assert sum(r[f"r{i}"] for i in range(65)) == r["words"]
        assert sum(i * r[f"r{i}"] for i in range(65)) == r["rank"]
        assert not k or r["with_signal"] == r["words"] - r["r0"]
        assert r["block"] not in seen[k]
        seen[k].add(r["block"])
        u, v = last.get(k, (-1, 0))
        assert u <= lo
        if u == lo:
            r["with_signal"] -= int(v and r["left"])
            r["words"] -= 1
        last[k] = (hi, r["right"])
        sums[k].update(r)
    print(
        "window blocks touched_words words_with_signal bytes_with_signal bits_with_signal sum_word_rank per_eight_bytes"
    )
    for k, c in sums.items():
        assert len(seen[k]) == 233 and c["bytes"] == 209691304
        print(
            k,
            len(seen[k]),
            c["words"],
            c["with_signal"],
            c["byte_signal"],
            c["bit_signal"],
            c["rank"],
            round(c["rank"] * 8 / c["bytes"], 6),
        )


if __name__ == "__main__":
    for f in sys.argv[1:]:
        print(f)
        rank(f)
