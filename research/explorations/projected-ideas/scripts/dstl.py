"""Read a dstl 1 log (research/projectors/FORMAT.md) into numpy arrays."""

import numpy as np


def read(path):
    """Return (header dict, structured record array) of a dstl 1 log."""
    data = open(path, "rb").read()
    pos, hdr = 0, {"meta": [], "regions": {}, "stages": {}}
    while True:
        k = data.index(b"\n", pos)
        line = data[pos:k].decode()
        pos = k + 1
        if line == "end":
            break
        f = line.split(" ")
        if f[0] == "region":
            hdr["regions"][f[2]] = (int(f[3], 16), int(f[4]))
        elif f[0] == "stage":
            hdr["stages"][int(f[1])] = f[2]
        elif f[0] == "meta":
            hdr["meta"].append(line[5:])
    rec = np.frombuffer(
        data[pos:],
        dtype=np.dtype(
            [("addr", "<u8"), ("dep", "<u4"), ("size", "<u2"), ("kind", "u1"), ("stage", "u1")]
        ),
    )
    return hdr, rec
