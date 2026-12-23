"""Executable tiny-block reference for the three designs (plain Python, exact).
Block = BWT of an RLE1-coded text, bzip2 conventions (rotations sorted, ties by index)."""
import sys
sys.path.insert(0, '.')
import bz

def bwt(t: bytes):
    n = len(t)
    rot = sorted(range(n), key=lambda i: (t[i:] + t[:i], i))
    L = bytes(t[(i - 1) % n] for i in rot)
    orig = rot.index(0)
    return L, orig, rot

def runs_of(L):
    out = []; i = 0
    while i < len(L):
        j = i
        while j < len(L) and L[j] == L[i]: j += 1
        out.append((i, L[i], j - i)); i = j
    return out

def psi_of(L):
    return sorted(range(len(L)), key=lambda i: (L[i], i))     # psi[j] = row of j-th smallest

def tour(L, orig):
    psi = psi_of(L); p = psi[orig]; out = bytearray()
    for _ in range(len(L)):
        out.append(L[p]); p = psi[p]
    return bytes(out), psi

# ---------- Design A: destination-first run-space tour (LF counters + move structure) ----------
def design_A(L, orig):
    n = len(L); cnt = [0] * 256
    for c in L: cnt[c] += 1
    C = [0] * 257
    for c in range(256): C[c + 1] = C[c] + cnt[c]
    seen = [0] * 256; R = runs_of(L); pieces = []
    for (s, c, w) in R:                      # counters give the LF image of every run for free
        pieces.append((s, w, c, C[c] + seen[c])); seen[c] += w
    starts = [p[0] for p in pieces]
    import bisect
    fan = []
    for (s, w, c, d) in pieces:              # input-run starts inside each output interval
        fan.append(bisect.bisect_left(starts, d + w) - bisect.bisect_left(starts, d))
    # backward tour over runs: n hops, one per byte
    row = orig; out = bytearray(); hops = 0
    for _ in range(n):
        k = bisect.bisect_right(starts, row) - 1
        s, w, c, d = pieces[k]
        out.append(c); row = d + (row - s); hops += 1
    return bytes(reversed(out)), pieces, fan, hops

# ---------- Design B: record-anchored lanes (lane boundaries from the F staircase) ----------
def design_B(L, orig, anchor_byte):
    n = len(L); psi = psi_of(L)
    F = sorted(L)
    rows = [i for i in range(n) if F[i] == anchor_byte]       # F-bucket rows, known without hopping
    if not rows: return None
    anchors = set(rows)
    # tour text-order from origin: text[t]=F[row_t]; row_{t+1}=psi[row_t].  Segment i starts at psi[a] for each
    # anchor row a and walks (collecting F bytes) until the next anchor row is reached.
    segs = {}
    for a in rows:
        r = psi[a]; body = []; steps = 0
        while True:
            body.append(F[r]);   steps += 1
            if F[r] == anchor_byte and r in anchors: break
            r = psi[r]
            if steps > n: return 'cycle>n'
        segs[a] = (bytes(body), r)                             # ends AT the next anchor row
    return rows, segs

# ---------- Design C: inverse + RLE1 + CRC in one computation (CRC from runs) ----------
def crc_update_run(crc, byte, k):                  # CRC of k copies of a byte, folded (bytewise here; the claim
    for _ in range(k):                              # is about *where* it happens, not its speed)
        crc = ((crc << 8) & 0xFFFFFFFF) ^ bz._T[(crc >> 24) ^ byte]
    return crc

def design_C(L, orig):
    out, psi = tour(L, orig)                        # RLE1-coded bytes in text order
    bz.crc32_bz(b'')                                # init table
    crc = 0xFFFFFFFF; i = 0; prev = -1; run = 0; expanded = bytearray(); n = len(out)
    while i < n:
        c = out[i]; i += 1
        crc = crc_update_run(crc, c, 1); expanded.append(c)
        if c == prev:
            run += 1
            if run == 4:
                k = out[i]; i += 1
                crc = crc_update_run(crc, c, k); expanded.extend(bytes([c]) * k); run = 0; prev = -1
        else:
            prev = c; run = 1
    return bytes(expanded), crc ^ 0xFFFFFFFF

def show(t, anchor=None):
    L, orig, rot = bwt(t)
    print('TEXT', t, 'n', len(t))
    print(' L   ', L, 'orig', orig, 'runs', runs_of(L))
    out, psi = tour(L, orig); assert out == t, (out, t)
    a_out, pieces, fan, hops = design_A(L, orig); assert a_out == t
    print(' A  : LF pieces (start,width,byte,dest) =', pieces)
    print('      fan-in (input run starts per output interval) =', fan, ' tour hops =', hops, 'for', len(runs_of(L)), 'runs')
    if anchor is not None:
        r = design_B(L, orig, anchor)
        print(' B  : anchors (rows of F-bucket %r) =' % bytes([anchor]), r if r is None or isinstance(r, str) else r[0])
        if r is not None and not isinstance(r, str):
            for a, (body, endrow) in r[1].items(): print('        lane from psi[%d] -> %r ends at anchor row %d' % (a, body, endrow))
    ex, crc = design_C(L, orig)
    print(' C  : crc', hex(crc), 'expanded', ex)
    return L, orig

if __name__ == '__main__':
    bz.crc32_bz(b'')
    show(b'abracadabra$abracadabra$', ord('$'))
    print()
    show(b'abababab', ord('b'))
    print()
    show(b'aaaaaaaabc', ord('c'))      # RLE1 not applied here: shows run-heavy L
    print()
    t = bytes([97]*4 + [3] + [98]*2)    # RLE1-coded 'aaaaaaa' + 'bb'
    L, orig, _ = bwt(t); ex, crc = design_C(L, orig)
    print('RLE1 block', list(t), '-> expands to', ex, 'crc ok', crc == bz.crc32_bz(ex))
