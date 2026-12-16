"""Exercise positive growth and refusal on a newly encoded direct OSF input."""
import bz2
import hashlib
from pathlib import Path
import tempfile

from direct import DEST, WIKI, dump, sha
from verify_direct import errors


def main():
    # Unlike short synthetic members, this input has enough independent
    # nontrivial context for both OSF and the release placement budget.
    with bz2.open(WIKI) as f:
        source = f.read(2_500_000)
    edited = bytearray()
    for i in range(0, len(source), 8179):
        edited.extend(source[i:i + 8179])
        for n in (4, 5, 6, 129, 255):
            edited.extend(b"\x01" + b"_" * n + b"\x02")
    expected = hashlib.sha256(edited).hexdigest()
    body = bz2.compress(edited, 9)
    tiny = bz2.compress(b"independent member", 1)
    with tempfile.TemporaryDirectory(dir=DEST) as tmp:
        p = Path(tmp) / "edits.bz2"
        p.write_bytes(body)
        print("compressed", len(body), sha(p))
        print("expanded", len(edited), expected)
        for arm in ("stock", "project", "project-census"):
            got, counters = dump(DEST / arm / "probe", p, "service")
            assert got == expected and counters["width"] > 0
            if arm == "project-census":
                assert counters["projected"] >= 2
                assert counters["placed"] > counters["raw"]
            print(arm, got, counters, flush=True)
        for name, at in (("BlockCrc", 10), ("StreamCrc", -3)):
            bad = bytearray(body)
            bad[at] ^= 0x80
            for prefix in (b"", tiny):
                p.write_bytes(prefix + bad)
                stock = errors(DEST / "stock/probe", p, "service")
                got = errors(DEST / "project/probe", p, "service")
                assert got == stock and name in got, (got, stock)
                print("prefix", len(prefix), got, flush=True)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Enable assertions")
    main()
