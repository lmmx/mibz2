"""Check an actual mixed stream of direct hits, span refusals, and ordinary short blocks."""

import bz2
import hashlib
from pathlib import Path
import random
import shutil
import subprocess as sp
import sys
import tempfile


def period(k):
    """The broad BWT alphabet and sevenfold repetition fill too many padded lines."""
    return random.Random(3923).randbytes(899_950 // k) * k


def crc_bad(data):
    """Corrupt just the first block CRC."""
    return data[:10] + bytes([data[10] ^ 128]) + data[11:]


def digest(p):
    """Hash in bounded space."""
    with p.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def main(v, tmp):
    """The first successful (A), refused (B) and short (C) blocks recur on the same reader."""
    pieces = [period(5), period(7), b"ab" * 49_996]
    streams = [bz2.compress(piece, compresslevel=9) for piece in pieces]
    order = [0, 1, 0, 2, 1, 0, 1, 0]
    path, out = tmp / "mixed.bz2", tmp / "mixed.out"
    path.write_bytes(b"".join(streams[i] for i in order))
    out.write_bytes(b"".join(pieces[i] for i in order))
    print("full", path.stat().st_size, digest(path), out.stat().st_size, digest(out))
    with (tmp / "reference").open("xb") as f:
        sp.run(["lbzip2", "-dc", "-n2", path], check=True, stdout=f)
    sp.run(["cmp", tmp / "reference", out], check=True)
    if sys.argv[2:] == ["retained"]:
        test = v / "test-refusal"
        shutil.copytree(v / "test-strip-ledger", test)
        for p in (path, out):
            shutil.copyfile(p, test / p.name)
        trace = test / "src/trace.rs"
        hook = "    fn route_history<I:"
        text = trace.read_text()
        assert text.count(hook) == 1
        rust = Path(__file__).with_name("retained.rs").read_text()
        trace.write_text(text.replace(hook, rust + "\n" + hook))
        return
    for placement in ("0", "w6", "w10"):
        seen = []
        for arm in ("base", "strip", "strip-check"):
            result = sp.run(
                [v / arm, path, placement, str(out.stat().st_size), out],
                capture_output=True,
                text=True,
                check=True,
            )
            values = result.stdout.split()
            assert values[1:3] == [placement.lstrip("w"), str(out.stat().st_size)]
            if arm == "strip-check":
                seen = result.stderr.splitlines()
            else:
                assert not result.stderr
        expected = [["OK", "REF"][i] for i in order if i != 2]
        signatures = [r.split()[0] for r in seen]
        assert sorted(signatures) == sorted(expected)
        assert placement != "0" or signatures == expected
        assert len(set(seen)) == 2
        print("placement", placement, len(seen), "validated", sorted(set(seen)))
    tests = []
    for i in range(len(order)):
        a = streams[order[i]]
        prior = b"".join(streams[k] for k in order[:i])
        remain = b"".join(streams[k] for k in order[i + 1 :])
        for corrupt in [crc_bad(a) + remain, a[:-5]]:
            p = tmp / f"bad-{len(tests)}.bz2"
            p.write_bytes(prior + corrupt)
            tests.append(p)
    for arm in ("base", "strip"):
        log = tmp / arm
        with log.open("xb") as f:
            sp.run([v / (arm + "-errors"), *tests], stdout=f, check=True)
        print(arm, len(tests), log.stat().st_size, digest(log))
    sp.run(["cmp", tmp / "base", tmp / "strip"], check=True)


if __name__ == "__main__":
    assert __debug__
    v = Path(sys.argv[1]).resolve()
    with tempfile.TemporaryDirectory(dir=v) as d:
        main(v, Path(d))
