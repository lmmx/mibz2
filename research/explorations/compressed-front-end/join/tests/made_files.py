#!/usr/bin/env python3
"""The made blocks of ../../counterexamples in whole files with right checksums, by two builds of tests/compare: every line must be the same.

usage: made_files.py MADE OUT STOCK OTHER [THREADS,..] [--census PROGRAM] [-v]
MADE: what `cfe-counterexamples MADE` wrote; OUT: a directory for the files; STOCK, OTHER: the two programs; PROGRAM: OTHER with its census

With a wrong checksum a file ends in an error, which the shipped decoder reports after the attempt has failed: the same line then comes
out whatever the lanes and the dense front did. Here a made
block is cut at its last bit (there it has zeros up to a whole byte, so what follows is not found) and gets the checksum that the stock program
computes for it, and the stream's is worked out, so a file of blocks that can be decoded is
sound: both programs must give its bytes by the direct route, without the fallback. A block that is an error in itself stays as it is.
Files of sound blocks only must be sound, or the check itself has failed. Nothing is timed.

Only lines of the direct route count as evidence for the new code. The public function takes that route where it is asked for as many threads as there are
cores, and does not say so: its lines are compared, and counted apart. With --census the made blocks named in `WAYS` must have gone the way that they were made
for, each alone in its file, and what became of all blocks is printed."""
import bz2
import itertools
import os
import pathlib
import random
import re
import subprocess
import sys

# made blocks, and what the census must say of each when it is alone in a file. `deepest`, `tight-0` to `-3` have all 256 byte values, so no lane is given them;
# `rows-*` have too many runs for the dense front: they stay as blocks that go the shipped way
WAYS = [
    (r"deepest-255", "read by a lane"),
    (r"tight-255-\d", "read by a lane"),
    (r"rows-taken-\d+", "dense front: taken"),
    (r"rows-in-all-65535", "ranks: under 65,536 rows"),
    (r"rows-in-all-6553[67]", "dense front: taken"),
]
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


def streams(blocks):
    """Blocks and their levels as a file: a stream for those of one level that stand together"""
    return b"".join(file([b for b, _ in g], level) for level, g in itertools.groupby(blocks, key=lambda x: x[1]))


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


def ways(program, threads, files):
    """The census of `files` in one process"""
    r = subprocess.run(["nice", program, "whole", threads, *map(str, files)], capture_output=True, text=True)
    assert r.returncode == 0, r.stderr[-600:]
    got = {m[2]: int(m[1]) for m in re.finditer(r"^census +(\d+) (.*)$", r.stdout + r.stderr, re.M)}
    assert got, f"{program} has no census"
    return got


def main():
    argv = sys.argv[1:]
    verbose = "-v" in argv and not argv.remove("-v")
    census = argv.pop(argv.index("--census") + 1) if "--census" in argv else None
    argv = [x for x in argv if x != "--census"]
    made, out, stock, other = pathlib.Path(argv[0]), pathlib.Path(argv[1]), argv[2], argv[3]
    threads = argv[4] if len(argv) > 4 else "1,2,3,10"
    out.mkdir(parents=True, exist_ok=True)
    for p in out.glob("*.bz2"):
        p.unlink()
    blocks, sound = {}, set()
    for p in sorted(made.glob("*.bz2")):
        s, level = bits(p.read_bytes()), int(p.read_bytes()[3:4])
        end = length(s[32:])
        # (one that is an error in itself: the end mark follows its last bit that is set)
        b = s[32 : 32 + end] if end else s[32:].rstrip("0")
        alone = out / "alone.bz2"
        # (twice: the first run says the block's checksum, the second that nothing else is wrong)
        for _ in range(2):
            alone.write_bytes(file([b], level))
            line = said(stock, "1", [alone])[0]
            crc = re.search(r"BlockCrc \{ stored: \d+, computed: (\d+)", line)
            if crc:
                b = b[:48] + f"{int(crc[1]):032b}" + b[80:]
        blocks[p.stem] = b, level
        if " bytes " in line:
            sound.add(p.stem)
        alone.unlink()
        if verbose:
            print(p.stem, len(b), line[:110])
    S = [(b, 9) for b in (words(1, 4000, 100_000), records(2, 14_000), words(3, 300, 120_000), records(4, 15_000))]
    names, good = list(blocks), {"sound": True}
    (out / "sound.bz2").write_bytes(streams(S * 3))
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
            (out / f"{n}-{how}.bz2").write_bytes(streams(bs))
    files = sorted(out.glob("*.bz2"))
    one, two = said(stock, threads, files), said(other, threads, files)
    differ = [(x, y) for x, y in itertools.zip_longest(one, two) if x != y]
    bad = [x for x in one + two if good[x.split(".bz2")[0]] != (" bytes " in x and not x.endswith("fallback"))]
    kinds = [re.fullmatch(r".* (\d+) (direct|public): (\d+ bytes )?.*?( fallback)?", x) for x in two]
    got = sum(k[2] == "direct" and bool(k[3]) and not k[4] for k in kinds)
    refused = sum(k[2] == "direct" for k in kinds) - got
    public = sum(k[2] == "public" for k in kinds)
    there = sum(k[2] == "public" and int(k[1]) >= os.cpu_count() and bool(k[3]) for k in kinds)
    print(f"{len(sound)} of {len(names)} made blocks are sound; {len(files)} files, threads {threads}: {len(one)} lines\n"
          f"  the direct route: {got} with bytes and no fallback, {refused} errors\n"
          f"  the public function: {public}, of which {there} with bytes and at least as many threads as the {os.cpu_count()} cores here, so by the direct route if the machine allows it\n"
          f"  {len(differ)} differ, {len(bad)} not sound as expected")
    if census:
        print("what became of all blocks, over both routes and all threads:")
        for what, n in ways(census, threads, files).items():
            print(f"  {n:7} {what}")
        for name in names:
            for of, want in WAYS:
                if re.fullmatch(of, name):
                    went = ways(census, "4", [out / f"{name}-alone.bz2"]).get(want, 0)
                    print(f"  {name} alone: {went} {want}")
                    if not went or name not in sound:
                        bad.append(f"{name} did not go the way it was made for")
    for x in differ[:10] + bad[:10]:
        print("   ", x)
    sys.exit(bool(differ or bad) or not got)


if __name__ == "__main__":
    main()
