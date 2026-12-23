"""Prices dictionary-line-index's named rival (DESIGN.md): backward search certifying a `\n`
count itself by an exact local RLE1 parse, instead of the Program tape.

Input: a directory of per-block outputs (`bzip2recover X.bz2`, then `bzip2 -dc` each
rec*.bz2 to rec*.out). Each block's T' (its text after RLE1) is rebuilt by libbzip2's RLE1 rule
from a fresh state (runs chunked at 255; 4..255 -> 4 bytes + count). The rebuild is checked by
asserting, per block, that the rival's exact formula
    out_nl = #0x0A in T' - #count bytes equal to 0x0A + sum(count byte after each aligned \n\n\n\n)
equals the block's real newline count, and on Wikidata by reproducing backward search's own
numbers (15,730 in T', 15,619 true, 37 of 233 blocks uncertified).

For every 0x0A in T' that follows four equal bytes (the rows backward search's certify() refuses
on), it measures the backward walk that resolves whether it is a count byte: back to the nearest
position s whose byte differs from s-1 and is not preceded by four equal bytes (a literal starting
a run: decoder state certain), or the block start. Each step is one LF in the BWT.

usage: python3 rival.py BLOCK_DIR OUT.tsv
"""
import sys, glob, os, collections
def rle1(out):
    t = bytearray(); cnt = []  # cnt[i] True if t[i] is a count byte
    i, n = 0, len(out)
    while i < n:
        c = out[i]; j = i
        while j < n and out[j] == c and j - i < 255: j += 1
        m = j - i
        if m < 4:
            t += bytes([c]) * m; cnt += [False] * m
        else:
            t += bytes([c]) * 4 + bytes([m - 4]); cnt += [False] * 4 + [True]
        i = j
    return bytes(t), cnt
def walk_len(t, p):
    # backward-only resolution: nearest sync s<p where state is certain
    s = p - 1
    while s > 0:
        if t[s] != t[s-1] and not (s >= 4 and t[s-4] == t[s-3] == t[s-2] == t[s-1]):
            return p - s
        s -= 1
    return p  # reached block start: fresh state
Q = 0x0A
d = sys.argv[1]
files = sorted(glob.glob(os.path.join(d, 'rec*.out')))
tot = collections.Counter(); walks = collections.Counter(); unc = 0; blocks_nl = 0
rows = []
for f in files:
    out = open(f, 'rb').read()
    t, cnt = rle1(out)
    onl = out.count(b'\n'); tnl = t.count(Q)
    if onl == 0 and tnl == 0: continue
    blocks_nl += 1
    amb = 0; truecnt = 0; grp = 0; wl = []
    for p in range(len(t)):
        if t[p] != Q: continue
        if p >= 4 and t[p-4] == t[p-3] == t[p-2] == t[p-1]:
            amb += 1; w = walk_len(t, p - 4); wl.append(w + 4)
            if cnt[p]: truecnt += 1
            if t[p-1] == Q and cnt[p]: pass
        if cnt[p] is False and p+1 < len(t) and cnt[p+1] and p>=3 and t[p-3]==t[p-2]==t[p-1]==Q:
            grp += 1
    # exact rival answer: tnl - count bytes equal Q + sum over aligned \n groups of their count byte
    ans = tnl - sum(1 for p in range(len(t)) if t[p]==Q and cnt[p]) + sum(t[p+1] for p in range(3,len(t)-1) if cnt[p+1] and t[p]==Q and not cnt[p])
    assert ans == onl, (f, ans, onl)
    uncert = amb > 0 or grp > 0
    unc += uncert
    for w in wl: walks[w] += 1
    tot['out_nl'] += onl; tot['tp_nl'] += tnl; tot['amb'] += amb; tot['countbytes_eq_nl'] += truecnt; tot['nl_groups'] += grp
    rows.append((os.path.basename(f), len(out), len(t), onl, tnl, amb, truecnt, grp, max(wl) if wl else 0, int(uncert)))
print('blocks_with_nl', blocks_nl, 'uncertified_by_rule', unc, dict(tot))
print('walk length (LF steps incl. the 4) histogram', sorted(walks.items()))
with open(sys.argv[2], 'w') as o:
    o.write('block\tout_bytes\ttprime_bytes\tout_nl\ttprime_nl\tambiguous_rows\tcount_bytes_eq_nl\tnl_groups\tmax_walk\tuncertified\n')
    for r in rows: o.write('\t'.join(map(str, r)) + '\n')
