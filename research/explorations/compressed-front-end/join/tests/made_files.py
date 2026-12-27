#!/usr/bin/env python3
"""The made blocks of ../../counterexamples in whole files with right checksums, by two builds of tests/compare: every line must be the same.

usage: made_files.py MADE OUT STOCK OTHER [THREADS,..] [-v]
MADE: what `cfe-counterexamples MADE` wrote; OUT: a directory for the files; STOCK, OTHER: the two programs

../../counterexamples/whole.py puts 0 for every block's and stream's checksum, so each of its files ends in an error, which the shipped
decoder reports after the attempt has failed. The same line then comes out whatever the lanes and the dense front did. Here a made
block is cut at its last bit (there it has zeros up to a whole byte, so what follows is not found) and gets the checksum that the stock program
computes for it, and the stream's is worked out, so a file of blocks that can be decoded is
sound: both programs must give its bytes by the direct route, without the fallback. A block that is an error in itself stays as it is.
Files of sound blocks only must be sound, or the check itself has failed. Nothing is timed."""
import bz2
import itertools
import pathlib
import random
import re
import subprocess
import sys

BLOCK, END = f"{0x314159265359:048b}", f"{0x177245385090:048b}"


def bits(b):
    return f"{int.from_bytes(b, 'big'):0{8 * len(b)}b}"


def file(blocks, level=9):
    crc = 0
    for b in blocks:
        assert b[:48] == BLOCK
        crc = ((crc << 1 | crc >> 31) & 0xFFFFFFFF) ^ int(b[48:80], 2)
    s = bits(b"BZh%d" % level) + "".join(blocks) + END + f"{crc:032b}"
    s += "0" * (-len(s) % 8)
    return int(s, 2).to_bytes(len(s) // 8, "big")


def length(s):
    """Where the block that begins `s` ends, by the format alone; `None` if its tables or symbols are not in order"""
    at = 48 + 32 + 25
    used = [at + 16 + 16 * sum(c == "1" for c in s[at : at + i]) for i in range(16) if s[at + i] == "1"]
    alpha = sum(s[u : u + 16].count("1") for u in used) + 2
    at += 16 + 16 * len(used)
    tables, sels = int(s[at : at + 3], 2), int(s[at + 3 : at + 18], 2)
    at += 18
    order, which = list(range(tables)), []
    for _ in range(sels):
        n = s.index("0", at) - at
        if n >= tables:
            return None
        order.insert(0, order.pop(n))
        which.append(order[0])
        at += n + 1
    codes = []
    for _ in range(tables):
        now, lens = int(s[at : at + 5], 2), []
        at += 5
        for _ in range(alpha):
            while s[at : at + 1] == "1":
                now += 1 if s[at + 1] == "0" else -1
                at += 2
            if not 1 <= now <= 20 or at >= len(s):
                return None
            at += 1
            lens.append(now)
        code, book = 0, {}
        for n in range(1, 21):
            for symbol, m in enumerate(lens):
                if m == n:
                    book[f"{code:0{n}b}"] = symbol
                    code += 1
            code <<= 1
        codes.append(book)
    for w in which:
        for _ in range(50):
            n = next((n for n in range(1, 21) if s[at : at + n] in codes[w]), None)
            if n is None:
                return None
            at += n
            if codes[w][s[at - n : at]] == alpha - 1:
                return at
    return None


def compressed(raw):
    assert len(raw) <= 890_000
    s = bits(bz2.compress(raw, 9))
    return s[32 : s.rindex(END)]


def words(seed, n_words, n):
    r = random.Random(seed)
    w = [bytes(r.randrange(97, 123) for _ in range(r.randrange(2, 9))) for _ in range(n_words)]
    return compressed(b" ".join(r.choice(w) for _ in range(n)))


def records(seed, n):
    r = random.Random(seed)
    return compressed(b"".join(b'<item id="%d"><name>%s</name><value>none</value></item>\n' % (k, r.choice([b"alpha", b"beta", b"gamma"])) for k in range(n))[:890_000])


def said(program, threads, files):
    r = subprocess.run(["nice", program, "whole", threads, *map(str, files)], capture_output=True, text=True)
    assert r.returncode == 0, r.stderr[-600:]
    return r.stdout.splitlines()


def main():
    made, out, stock, other = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]), sys.argv[3], sys.argv[4]
    threads = sys.argv[5] if len(sys.argv) > 5 and sys.argv[5] != "-v" else "1,2,3,10"
    out.mkdir(parents=True, exist_ok=True)
    for p in out.glob("*.bz2"):
        p.unlink()
    blocks, sound = {}, set()
    for p in sorted(made.glob("*.bz2")):
        s = bits(p.read_bytes())
        end = length(s[32:])
        # (one that is an error in itself: the end mark follows its last bit that is set)
        b = s[32 : 32 + end] if end else s[32:].rstrip("0")
        alone = out / "alone.bz2"
        # (twice: the first run says the block's checksum, the second that nothing else is wrong)
        for _ in range(2):
            alone.write_bytes(file([b]))
            line = said(stock, "1", [alone])[0]
            crc = re.search(r"BlockCrc \{ stored: \d+, computed: (\d+)", line)
            if crc:
                b = b[:48] + f"{int(crc[1]):032b}" + b[80:]
        blocks[p.stem] = b
        if " bytes " in line:
            sound.add(p.stem)
        alone.unlink()
        if "-v" in sys.argv:
            print(p.stem, len(b), line[:110])
    S = [words(1, 4000, 100_000), records(2, 14_000), words(3, 300, 120_000), records(4, 15_000)]
    names, good = list(blocks), {"sound": True}
    (out / "sound.bz2").write_bytes(file(S * 3))
    for k, n in enumerate(names):
        x, m = blocks[n], names[(k + 7) % len(names)]
        y = blocks[m]
        for how, bs, ok in [
            ("alone", [x], n in sound),
            ("first", [x, S[0], S[1]], n in sound),
            ("second", [S[1], x, S[0]], n in sound),
            ("last", [S[0], S[1], S[3], x], n in sound),
            ("two", [S[1], x, y, S[2]], {n, m} <= sound),
            ("both", [x, x] * 6, n in sound),
        ]:
            good[f"{n}-{how}"] = ok
            (out / f"{n}-{how}.bz2").write_bytes(file(bs))
    files = sorted(out.glob("*.bz2"))
    one, two = said(stock, threads, files), said(other, threads, files)
    differ = [(x, y) for x, y in itertools.zip_longest(one, two) if x != y]
    bad = [x for x in one + two if good[x.split(".bz2")[0]] != (" bytes " in x and not x.endswith("fallback"))]
    got = sum(" bytes " in x and not x.endswith("fallback") for x in two)
    print(f"{len(sound)} of {len(names)} made blocks are sound; {len(files)} files, threads {threads}: {len(one)} lines, {got} with bytes and no fallback, "
          f"{len(two) - got} others; {len(differ)} differ, {len(bad)} not sound as expected")
    for x in differ[:10] + bad[:10]:
        print("   ", x)
    sys.exit(bool(differ or bad) or not got)


if __name__ == "__main__":
    main()
