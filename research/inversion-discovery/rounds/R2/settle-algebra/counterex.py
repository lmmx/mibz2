"""counterexamples for the RLE1 side conditions (why 'inert' and seam demotion are needed)."""
import numpy as np
import crcalg as A


def post(T):
    T = np.frombuffer(T, np.uint8)
    s, k = A.rle1_frames(T)
    out, pos = A.rle1_decode(T, s, k)
    return out, pos, s.tolist(), k.tolist()


W = b"aaaa\x05" + b"bcdefghijklmnopqr"      # NON-INERT long word (22 B, starts with a quartet)
for ctx in (b"zb", b"za"):
    out, pos, s, k = post(ctx + W + b"Z")
    a, e = pos[len(ctx)], pos[len(ctx) + len(W)]
    seg = out[a:e].tobytes()
    print(f"non-inert W after {ctx!r}: frames {s} counts {k}; W emits {len(seg)} B, C_raw = {A.crc_raw(seg):#010x}")
X = b"0123456789abcdefgaa"                    # inert, ends with 'aa'
Y = b"aaxyz0123456789abcdef"                  # inert, starts with 'aa'
out, pos, s, k = post(X + Y + b"Q")
print(f"inert|inert seam: frames {s} counts {k}; count byte at {[x + 4 for x in s]}, Y spans [{len(X)}, {len(X) + len(Y)}) "
      f"-> Y holds the count byte, emits {pos[len(X)+len(Y)] - pos[len(X)]} B not {len(Y)}: must be demoted (X keeps its term)")
