#!/usr/bin/env python3
"""Signed CPU intervals, and how much worker cleanup matters to conclusions."""

import argparse
import hashlib
import math
from pathlib import Path
from statistics import fmean, median
import tarfile

import boundary as b
import caller
import ledger as l
import occupancy as o

COMPONENT = "e485a88c45db546b73571df7bebfcb4454ba4fb552c492e25fc5b00eeb5bf22d"
RUST = {
    "thread/scoped.rs": "1b6a7e973c69b26c1883fde6e5665409afbd4dd38f4ca300ca0771033621e555",
    "sys/thread/unix.rs": "bce2afecbdd5eaf6f10f10e220a87ed12a8c24df798db6d77f866cfea8f86852",
}
PINS = {
    l.V38: "c550245c91f654cdf368451823ca5d5e38a87655",
    l.RELEASE: "c550245c91f654cdf368451823ca5d5e38a87655",
    b.PIN: "ae0bfc38b120fccfe9383b336a5a2e9c41977760",
}
AMOUNTS = (0, 1, 9, 45, 90)


def sources(src):
    assert hashlib.sha256(src.read_bytes()).hexdigest() == COMPONENT
    with tarfile.open(src, "r:xz") as tf:
        data = {}
        for m in tf:
            if m.isfile() and "/library/std/src/" in m.name:
                name = m.name.split("/library/std/src/")[1]
                if name in RUST:
                    assert name not in data
                    raw = tf.extractfile(m).read()
                    assert hashlib.sha256(raw).hexdigest() == RUST[name]
                    data[name] = raw.decode().splitlines()
    s, u = data["thread/scoped.rs"], data["sys/thread/unix.rs"]
    assert "destructors of thread-local variables" in s[83] and "num_running_threads.load" in s[160]
    assert "including all destructors" in s[295] and "self.0.join()" in s[322]
    assert "pthread_join" in u[130] and "pthread_detach" in u[146]
    caller.source()
    for ref, blob in PINS.items():
        impl = l.blob(ref, "src/placed/contiguous.rs")
        assert hashlib.sha1(b"blob " + str(len(impl)).encode() + b"\0" + impl).hexdigest() == blob
        text = impl.decode().split("#[cfg(all(test, not(miri)))]")[0]
        assert text.count(".spawn_scoped(") == 2 and text.count(".join()") == 1
        assert text.index("h.join()") < text.index(".spawn_scoped(scope, || run(decoder))")
        ab = l.blob(ref, "examples/ab.rs")
        assert (
            ab == l.blob(l.RELEASE, "examples/ab.rs")
            and b'("read_s", span(self.start, self.read))' in ab
        )
    print(
        "rust-src 1.99.1 verified. Scanner joins explicitly. Epoch handles dropped. Same benchmark clocks."
    )


def signed(r, extra):
    """All values in milliseconds, including CPU in worker-ms prior to dividing by ten."""
    m, lo, hi, lo2, hi2 = caller.interval(r)
    t, w, q, read = [r[k] * 1e3 for k in ("api_s", "wall", "cpu", "read_s")]
    e = (r["t_exit_unix_ns"] - r["t_spawn_unix_ns"]) / 1e6
    ex = e + (5 if extra else 0)
    mx = m - (20 if extra else 0)
    dq = o.CPU_Q + (1 if extra else 0)
    lower = (9 * (t - o.API_Q) - q - dq + mx) / 10
    upper = (9 * (t + o.API_Q) + 2 * ex - w + o.WALL_Q - q + dq) / 10
    assert math.isclose(max(0.0, lower), lo2 if extra else lo, abs_tol=1e-10)
    assert math.isclose(upper, hi2 if extra else hi, abs_tol=1e-10)
    cost = q - dq - 2 * ex + (w - o.WALL_Q) + t - o.API_Q
    # The caller is alone before decode. A worker can't run any cleanup before returning its job.
    post = ex - (t - o.API_Q) - (read - o.API_Q)
    assert post >= 0
    caller_min = max(0.0, mx - ex + t - o.API_Q)
    raw_max = min(t + o.API_Q, (9 * (t + o.API_Q) + ex - mx) / 10)
    nine_max = min(raw_max, upper + 9 * post / 10)
    assert lower <= nine_max and caller_min <= cost
    assert math.isclose(cost + 10 * upper, 10 * t + 8 * o.API_Q, abs_tol=1e-8)
    return lower, upper, cost, caller_min, post, raw_max, nine_max


def release():
    rows = list(o.read())
    assert len(rows) == 48
    for f in [l.W, l.X]:
        for request in (10, 20):
            group = [r for r in rows if r["corpus"] == f and r["threads"] == request]
            l.check_grid(group, 12)
            initial = median(r["api_s"] * 1e3 for r in group)
            for loose in [False, True]:
                vs = [signed(r, loose) for r in group]
                low, up, c, m, p, raw, nine = zip(*vs, strict=True)
                flag = "loose" if loose else "nominal"
                l.fmt(
                    f,
                    request,
                    flag,
                    "negative",
                    sum(h < 0 for h in low),
                    "charged_lo/10 hi/10",
                    median(low),
                    median(up),
                    "physical_hi/10 caller nine",
                    median(raw),
                    median(nine),
                    "median_post_envelope",
                    median(p),
                )

                def floor(amount, c=c, m=m):
                    return median(max(x - amount, y) for x, y in zip(c, m, strict=True)) / 10

                if f == l.X:
                    for cap in AMOUNTS:
                        u = median(min(x + cap / 10, y) for x, y in zip(up, raw, strict=True))
                        l.fmt(
                            "total_R",
                            cap,
                            "physical_hi/10",
                            u,
                            "median_pack_floor",
                            floor(cap),
                            "displayed_saving_ceiling",
                            initial - floor(cap),
                            "max_saving_with_rounding",
                            initial + o.API_Q - floor(cap),
                        )
                    left, right = 0.0, max(c)
                    assert floor(left) > o.TARGET >= floor(right)
                    for _ in range(55):
                        middle = (left + right) / 2
                        if floor(middle) > o.TARGET:
                            left = middle
                        else:
                            right = middle
                    assert math.isclose(floor(right), o.TARGET, abs_tol=1e-8)
                    l.fmt(
                        "target requires uniform cap at least",
                        right,
                        "if shared over nine",
                        right / 9,
                    )
                    full = median(max(x - 9 * z, y) for x, y, z in zip(c, m, p, strict=True)) / 10
                    l.fmt(
                        "caller-only floor",
                        median(m) / 10,
                        "nine-envelope floor",
                        full,
                        "above target",
                        full > o.TARGET,
                    )


def paired():
    cells = b.archive(b.references())
    counts = [0, 0, 0]
    print("x4 historical signed. CPU saving is per place. Crossover allowances in worker-ms.")
    for (layout, n, name), group in cells.items():
        if name not in b.MAIN:
            continue
        results = []
        for i in b.ROUNDS:
            a, t = [group[i][key] for key in b.SIDES]
            old = b.diffs(b.quantities(a), b.quantities(t))
            dt = (a["api_s"] - t["api_s"]) * 1e3
            one = [dt]
            counts[0] += 2
            for k, extra in (("c", False), ("s", True)):
                la, ua, *_ = signed(a, extra)
                lt, ut, *_ = signed(t, extra)
                counts[1 + int(extra)] += int(la < 0) + int(lt < 0)
                lower = dt - 0.001 - ua + lt
                upper = dt + 0.001 - la + ut
                assert math.isclose(lower - min(0.0, lt), old[k + "low"], abs_tol=1e-8)
                assert math.isclose(upper + min(0.0, la), old[k + "high"], abs_tol=1e-8)
                one.extend([lower, upper])
            results.append(one)
        if name == l.X:
            dt, cl, ch, sl, sh = map(fmean, zip(*results, strict=True))
            l.fmt(
                layout,
                n,
                "wall_saved",
                dt,
                "nominal",
                cl,
                ch,
                "loose",
                sl,
                sh,
                "nominal_majority",
                cl > dt / 2,
                "loose_positive",
                sl > 0,
                "excess_R_at_half",
                10 * (cl - dt / 2),
                10 * (sl - dt / 2),
                "excess_R_at_zero",
                10 * cl,
                10 * sl,
            )
    print("Original Wikidata payloads checked/negative nominal/negative loose", *counts)
    assert counts[0] == 240


if __name__ == "__main__":
    assert __debug__
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("rust_src", type=Path)
    sources(p.parse_args().rust_src)
    release()
    paired()
