"""a file from the model's blocks as made.py makes it, but the first room for the output comes from padded headers of the blocks behind the first wait"""
from made import *
def fill(blocks, setup):
    """blocks[1:setup] are behind the wait: pad so many of them that the estimate is the output"""
    need = sum(map(model.out, blocks)); f = []; per = lambda l: PER * l // 9
    ds = [padded(aby(b[1]), b[2]) if b[0] == "b" and b[2] else aby(b[1]) if b[0] == "b" else col(b[1]) if b[0] == "c" else padded(bz2.compress(b"x", 1), b[1]) if b[0] == "s" else lst(b[1]) for b in blocks]
    lv = [b[1] if b[0] == "c" else 9 for b in blocks]
    est = lambda i: min(per(ds[i][3] - 48), 4 * len(ds[i]) - 44)
    left = need + 2000 - sum(est(i) for i in range(len(ds))); added = 0
    for i in range(1, setup):
        if left <= 0: break
        a = min(left, per(ds[i][3] - 48) - est(i)); ms = a / 4 * 8 / STEPS_MS + 0.001; b0 = est(i); ds[i] = padded(ds[i], ms); left -= est(i) - b0; added += ms
    return b"".join(ds), left, added
