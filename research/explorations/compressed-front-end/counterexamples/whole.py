#!/usr/bin/env python3
"""The made blocks inside whole files, and what two builds of `../join/tests/compare` say of them: every line must be the same.
usage: whole.py DIR A B [THREADS,..]   DIR: what `cfe-counterexamples DIR` wrote; A, B: the two programs (stock first)

A block goes alone, first, last and between sound blocks, next to another made one, and each of these with the made block's room padded to more than
2^16 bits: only so long a block is read in a pair with its neighbour. Nothing is timed."""
import bz2, itertools, pathlib, random, subprocess, sys
END = 0x177245385090
def bits(b): return f"{int.from_bytes(b, 'big'):0{8 * len(b)}b}"
def sound(seed, words, n):
    r = random.Random(seed); w = [bytes(r.randrange(97, 123) for _ in range(r.randrange(2, 9))) for _ in range(words)]
    raw = b" ".join(r.choice(w) for _ in range(n)); assert len(raw) < 890_000
    s = bits(bz2.compress(raw, 9)); return s[32:s.rindex(f"{END:048b}")]
def dense(seed, n):
    # long runs of few bytes after the transform: the dense front's kind of block
    r = random.Random(seed); lines = [b"<item id=\"%d\"><name>%s</name><value>none</value></item>\n" % (k, r.choice([b"alpha", b"beta", b"gamma"])) for k in range(n)]
    s = bits(bz2.compress(b"".join(lines)[:890_000], 9)); return s[32:s.rindex(f"{END:048b}")]
here, a, b = pathlib.Path(sys.argv[1]), sys.argv[2], sys.argv[3]; threads = sys.argv[4] if len(sys.argv) > 4 else "1,2,3,10"
made = {p.stem: bits(p.read_bytes())[32:] for p in sorted(here.glob("*.bz2"))}
S = [sound(1, 4000, 100_000), dense(2, 14_000), sound(3, 300, 120_000), dense(4, 15_000)]
out = here / "whole"; out.mkdir(exist_ok=True); [p.unlink() for p in out.glob("*.bz2")]
def put(name, blocks):
    s = f"{int.from_bytes(b'BZh9', 'big'):032b}" + "".join(blocks) + f"{END:048b}" + "0" * 32
    (out / f"{name}.bz2").write_bytes(int(s.ljust(-(-len(s) // 8) * 8, "0"), 2).to_bytes(-(-len(s) // 8), "big"))
names = list(made)
for k, n in enumerate(names):
    for wide in ("", "0" * 66_000):
        x, y, w = made[n] + wide, made[names[(k + 7) % len(names)]] + wide, "-wide" if wide else ""
        put(f"{n}{w}-first", [x, S[0], S[1]]); put(f"{n}{w}-second", [S[1], x, S[0]]); put(f"{n}{w}-last", [S[0], S[1], S[3], x]); put(f"{n}{w}-two", [S[1], x, y, S[2]])
put("sound", S * 3)
files = sorted(map(str, out.glob("*.bz2"))) + sorted(map(str, here.glob("*.bz2")))
said = [subprocess.run([p, "whole", threads, *files], capture_output=True, text=True) for p in (a, b)]
assert all(r.returncode == 0 for r in said), [r.stderr[-400:] for r in said]
one, two = (r.stdout.splitlines() for r in said)
diff = [(x, y) for x, y in itertools.zip_longest(one, two) if x != y]
print(f"{len(files)} files, threads {threads}: {len(one)} lines, {len(diff)} differ; {sum('Err' in x or 'rror' in x or 'Bad' in x for x in one)} errors among them")
for x, y in diff[:10]: print(" stock:", x[:300], "\n other:", y and y[:300])
sys.exit(bool(diff) or len(one) < len(files))
