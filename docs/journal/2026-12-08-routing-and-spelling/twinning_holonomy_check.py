"""15:38Z: lap-by-lap offset difference of two RLE1 decoders entering one periodic context on different tracks.
copy -> synchronised constant; swap -> alternation with zero two-lap weight; identity -> drift at the alternating
sum of the byte values of the runs of length 4 mod 5 (a violation of Choffrut's twinning property)."""

from positional_action_duality import step


def image(ms):
    if any(m % 5 in (1, 2, 3) for m in ms):
        return "copy"
    return "swap" if sum(m % 5 == 4 for m in ms) % 2 else "identity"


def lap_differences(u, laps):
    s, t = None, (250, 4)  # idle vs pending on a byte not in u
    zs = zt = 0
    out = []
    for _ in range(laps):
        for c in u:
            s, a = step(s, c)
            t, b = step(t, c)
            zs += a
            zt += b
        out.append(zt - zs)
    return out, s == t


for ms, vals in [
    ((4, 4), (2, 3)),
    ((4, 4), (3, 3 + 0)),
    ((4, 4), (2, 9)),
    ((5, 5), (2, 3)),
    ((9, 4), (2, 3)),
    ((4, 9), (7, 2)),
    ((4, 4, 4), (2, 3, 4)),
    ((4, 5), (2, 3)),
    ((4, 4, 4, 4), (2, 3, 4, 6)),
    ((4, 4, 2), (2, 3, 4)),
    ((5, 4, 4), (2, 3, 4)),
    ((4, 10, 4), (5, 3, 9)),
]:
    if len(set(vals)) < len(vals):
        continue
    u = sum(((v,) * m for v, m in zip(vals, ms)), ())
    d, synced = lap_differences(u, 8)
    steps = [b - a for a, b in zip(d, d[1:])]
    kind = (
        "constant"
        if len(set(d[1:])) == 1
        else ("alternating" if len(set(d[::2][1:])) == 1 and len(set(d[1::2])) == 1 else "drift")
    )
    print(
        f"runs {ms} bytes {vals}: image {image(ms):8s} lap differences {d}  -> {kind}{' (synchronised)' if synced else ''}"
    )
