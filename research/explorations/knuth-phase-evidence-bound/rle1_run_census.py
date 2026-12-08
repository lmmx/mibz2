#!/usr/bin/env python3
"""Count RLE1 run-extension bytes (bytes beyond the 4 literal bytes of each run chunk of up to
259) in a .bz2 file's decoded output: the bytes an x^(8m) mod p CRC jump could skip.

Usage: python3 rle1_run_census.py FILE.bz2"""
import bz2, sys, re, collections
d = bz2.decompress(open(sys.argv[1],'rb').read())
n=len(d)
# RLE1 semantics: runs of identical bytes split into chunks of up to 259: 4 literal + count(0..255)
ext=0; hist=collections.Counter(); runs=0
for m in re.finditer(rb'(.)\1{4,}', d, re.S):
    L=len(m.group(0))
    while L>=4:
        c=min(L,259); hist[c]+=1; ext+=c-4; runs+=1; L-=c
        if L<4: break
print("bytes",n,"runs>=5",runs,"ext bytes",ext,"frac %.3e"%(ext/n))
print("top", hist.most_common(8))
big=sum(c-4 for c,k in hist.items() for _ in range(k) if c>=64)
print("ext in runs>=64: %.3e"%(big/n))
