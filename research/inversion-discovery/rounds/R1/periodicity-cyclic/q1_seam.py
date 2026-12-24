"""RLE1 seams: replication must happen on T (pre-RLE1), never on RLE1-decoded bytes.
T = u^k with a 4-run across the u|u seam: the count byte comes from the next copy."""
from q1_periodic import rle1_decode, construct, records_255, bwt_rot, crc_bz, walk
for u, k in ((b"aaxaa", 3), (b"abbb", 2), (b"aab", 4), (b"aaaa\x00b", 3)):
    T = list(u * k)
    L, rot = bwt_rot(T)
    p = rot.index(0)
    out, g, c = construct(records_255(L), p, len(T))
    assert out == T == walk(L, p) and g == k
    whole = rle1_decode(bytes(out))
    naive = rle1_decode(u) * k
    print(repr(u), k, "g", g, "seam-exact", len(whole), "naive", len(naive), "equal" if whole == naive else "DIFFER",
          "crc", hex(crc_bz(whole)), hex(crc_bz(naive)))
