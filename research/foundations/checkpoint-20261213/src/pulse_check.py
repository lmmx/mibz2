"""Compile tests of fixed unary selectors and fixed payload. Assertions always on."""

from pulsefile import Program
from pulse import Tape, test
from pathlib import Path
from hashlib import sha256
import random, argparse


def flag_program(n, t):
    # Compute on n possible addresses, copy a predicate to a flag and uncompute it.
    q = [(j % (n - 1), (-1) ** (j // (n - 1)) * (1 + j)) for j in range(t)]
    f = []
    for r, key in q:
        x = 2 * r
        f.extend((v, key) for v in (x + 1, x, x + 2, x + 1))
    return q, f + [(2 * n - 2, True)] + f[::-1]


def apply(seq, x):
    p = 0
    for r, k in seq:
        if test(k, x) and p in (r, r + 1):
            p = r + (p == r)
    return p


def syntax():
    rng = random.Random(967165)
    calls = 0
    commands = 0
    h = sha256()
    # Keep large widths symbolic when testing the transformation itself.
    for w in [False, True]:
        for head in [False, True]:
            for width in range(2, 11 if not w else 32):
                for r in range(width - 1):
                    t = Tape(width, [(r, 1)], wide=w, header=head)
                    commands += t.commands
                    calls += 1
                    for x in (0, 1):
                        assert t.lane(x) == (x if not r else 0)
                    if not w or (width <= 4 and r == 0):
                        for x in (0, 1):
                            h.update(t.parse(x)[0])
    cases = 0
    for w in (False, True):
        for head in (False, True):
            # All lanes through genuinely variable computations, always ending at 0 or 1.
            for n, steps in [(2, 2), (3, 4), (4, 5), (5, 6)]:
                source, gates = flag_program(n, steps)
                t = Tape(n * 2, gates, wide=w, header=head)
                for x in range(1 << steps):
                    assert t.lane(x) == (apply(source, x) == n - 1)
                    cases += 1
                if not w:
                    for u in range(3):
                        x = rng.randrange(1 << steps)
                        h.update(t.parse(x)[0])
    print(
        "single tests",
        calls,
        "commands",
        commands,
        "predicate tests",
        cases,
        "hash",
        h.hexdigest(),
        flush=True,
    )


def run(name, w, g, expected, inputs, wide, head, args):
    p = Program(w, g, wide, head)
    out = {}
    bits = 0
    for i, x in enumerate(inputs):
        assert p.t.lane(x) == expected(x)
        blob = p.check(x, args.verify)
        y = int(expected(x))
        bits |= y << i
        if y not in out:
            out[y] = blob
            if args.save:
                file = args.save / (name + "-" + str(y) + ".bz2")
                file.write_bytes(blob)
    assert len(out) == 2
    print(
        "case",
        name,
        "answer bits",
        hex(bits),
        "payload_sha256",
        sha256(p.payload.encode()).hexdigest(),
    )
    p.report()


def main(args):
    syntax()
    if args.save:
        args.save.mkdir(exist_ok=True, parents=True)
    for head in [False, True]:
        h = "selector" if head else "bit"
        for wide in (False, True):
            run(
                h + ("-wide" if wide else "-dense"),
                2,
                [(0, 1)],
                lambda x: x,
                [0, 1],
                wide,
                head,
                args,
            )
        for n, t in [(3, 3), (5, 8 if head else 18)]:
            q, g = flag_program(n, t)
            if t == 3:
                xs = range(1 << t)
            else:
                gen = random.Random(n * 1000 + t)
                xs = [0b1111, 0, 1, 2**t - 1] + [
                    gen.randrange(1 << t) for _ in range(3)
                ]
                if not any(apply(q, x) == n - 1 for x in xs):
                    xs += [next(x for x in range(1 << t) if apply(q, x) == n - 1)]
            run(
                h + str(n * 2),
                n * 2,
                g,
                lambda x: int(apply(q, x) == n - 1),
                xs,
                False,
                head,
                args,
            )


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("--verify", type=Path)
    p.add_argument("--save", type=Path)
    main(p.parse_args())
