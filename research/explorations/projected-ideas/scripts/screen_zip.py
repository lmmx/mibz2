"""Screen a6: two blocks' walks interleaved in one thread.

a5: two blocks' walks interleaved in one thread (16 chains), against the two walked one after
the other. Pairs of consecutive Open blocks; i9 model, warm, stream prefetch.
"""

import os, re, subprocess, sys
from concurrent.futures import ThreadPoolExecutor

logdir, xform, proj, outp = sys.argv[1:5]
names = sorted(os.listdir(logdir), key=lambda s: int(s[5:-5]))
pairs = [(names[i], names[i + 1]) for i in range(0, len(names) - 1, 2)]
tmp = os.environ["TMPDIR"]
EST = re.compile(r"estimate\t(\d+) cycles")


def est(path):
    """Return the latency projector's estimates (cycles) for a log."""
    out = subprocess.run(
        [proj, "latency", path, "--passes", "2", "--prefetch", "stream"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    return [int(x) for x in EST.findall(out)]


def one(p):
    """Project one pair interleaved and in turn."""
    a, b = (os.path.join(logdir, x) for x in p)
    z = os.path.join(tmp, f"zip-{p[0]}")
    subprocess.run([xform, "zip", z, a, b], check=True)
    c = os.path.join(tmp, f"cat-{p[0]}")
    subprocess.run([xform, "cat", c, a, b], check=True)
    rz, rc = est(z)[0], est(c)[0]
    os.remove(z)
    os.remove(c)
    return p[0][5:-5], p[1][5:-5], rc, rz


with ThreadPoolExecutor(4) as ex, open(outp, "w") as f:
    f.write("a\tb\tsequential_cycles\tinterleaved_cycles\tratio\n")
    for a, b, rc, rz in ex.map(one, pairs):
        f.write(f"{a}\t{b}\t{rc}\t{rz}\t{rz / rc:.4f}\n")
