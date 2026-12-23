claim: decoder-composition--huffman-boundary-quotient
by: codex
outcome: done
evidence: [Executable map, compiler, differential tests, raw trials and replay](https://github.com/lmmx/mibz2/tree/fbebabed0ae833c31e1a1547478126d401116292/research/composition-probes/huffman-boundary-quotient)

A row keyed at a fixed bit offset carries eight next-boundary cases.
Certify each elided prefix bit and feed the previous packed byte directly
to a variable shift. Recover symbols with one lookup into the live root.

Stop at paid compact scan against master 6bbab5dd. Resident Wikidata,
one CPU, 11 shuffled pairs per comparison. The loop compiler plus scan
took 1.591x stock CPU at five bits. Unrolling reduced the build surcharge
from 46.6% to 20.0% but paid scan still took 1.242 [1.041,1.481] times
stock. Even decoding each header four times on both sides costs 1.134
[1.040,1.237] at six bits. Closing at a whole root entry and wider
strides also lost. No workstation request.

The initial unrolled compiler packed an overflowing depth and failed
before timing. Guarding raw depth first restored bitwise row identity.
All timed forms matched 431 block transcripts, including 24,978,868
symbol bytes and patch positions. Three checked layouts match production
for 1,073 mutations, truncations and reference cases, validate accepted
entries on 1,398 enabled books and give exact CRC-checked full output.
