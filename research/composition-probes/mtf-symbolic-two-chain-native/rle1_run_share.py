"""Share of decoded bytes that RLE1 run extensions produce (bytes past the 4th of a run,
runs capped at 4 + 255), i.e. the CRC input a GF(2) run-folded CRC could skip.
python3 -I rle1_run_share.py corpora/wikidata.bz2"""
import bz2, re, sys
d = bz2.decompress(open(sys.argv[1], 'rb').read())
ext = runs = 0
for m in re.finditer(rb'(.)\1{3,}', d, re.S):
    n = m.end() - m.start()
    while n >= 4:
        k = min(n, 259); runs += 1; ext += k - 4; n -= k
print(len(d), runs, ext, ext / len(d))
