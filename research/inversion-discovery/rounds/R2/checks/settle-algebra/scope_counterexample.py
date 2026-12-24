"""Scope boundary of the specified skip map (flips at first/last fully covered chunk + kept|kept seam fix):
valid only when kept words are >= 16 B (LAM >= 15).  Below that a chunk can hold 3+ kept words or a seam chunk
need not be full; the flip-derived skip set then includes a chunk with non-kept bytes and the CRC is wrong
(a valid block would fail BlockCrc).  Outside the candidate's LAM 16-64 scope; recorded as a guard."""
import exact as X
src = open('exact.py').read().replace("from __future__ import annotations\n", "")
src = src.replace("            if LAM >= 15:\n", "            if True:\n").replace(
    '                assert skip == truth, ("skip map", sorted(skip ^ truth)[:5])', '                pass')
ns = {"__name__": "forced"}
exec(compile(src, 'exact_forced', 'exec'), ns)
words = [b'aa\x01\x01', b'a\x01\x01\x01', b'aa', b'a', b'\x01', b'\x01\x01\x01', b'a\x01\x01\x01', b'a', b'a']
dic = {i: w for i, w in enumerate(words)}
visits = list(range(len(words)))
out, fr = X.unrle_ref(b''.join(words))
ref = X.crc_bzip2(out)
print("words", words, "reference crc", hex(ref), "frames", fr)
for LAM, TILE in ((3, 8192), (3, 5), (16, 8192)):
    crc, _, _ = ns['construction_w'](visits, dic, LAM, TILE, True, {})
    print(f"LAM {LAM} TILE {TILE}: flip-skip-map crc {crc:#010x} {'match' if crc == ref else 'MISMATCH'}")
