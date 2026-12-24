"""Check both linked constructor bodies before running the paired clock."""

import hashlib
from pathlib import Path
import re
import sys


def check(path):
    text = path.with_suffix(".s").read_text()
    funcs = {}
    pool = []
    for row in text.splitlines():
        h = re.match(r"^[a-f0-9]+ <(.*)>:$", row)
        if h:
            current = funcs.setdefault(h[1], [])
        elif row.strip() and "\t" in row and funcs:
            current.append(row.strip())
            if re.search(r"\bcall\s", row):
                pool.append(row.strip())
    print(path.name, hashlib.sha256(path.read_bytes()).hexdigest())

    def one(pattern):
        (entry,) = [k for k in funcs if re.search(pattern, k)]
        rows = funcs[entry]
        assert all("%zmm" not in line for line in rows)
        callers = [r for r in pool if r.endswith(f"<{entry}>")]
        assert callers, entry
        print(entry, "lines", len(rows), "callers", len(callers))
        print(callers[0])
        return rows

    one("Kernel>::induced_out_scratch_flat$")
    base = one("::eliminate_narrow_bm8_avx2$")
    one("Kernel>::promised::<(true|false), false>$")
    one("::owner::order::acquire::<")
    trial = one("::owner::order::run::<(true|false), false,")
    for tag, rows in [("bm8", base), ("paid", trial)]:
        assert not any("copy_from_slice_impl" in line for line in rows)
        moves = [r for r in rows if "vmov" in r and "%ymm" in r]
        print(tag, "vector_moves", len(moves))
        assert len(moves) >= 4
        print("\n".join(moves[:10]))


if __name__ == "__main__":
    for mode in ["default", "jcc32"]:
        check(Path(sys.argv[1]) / mode)
