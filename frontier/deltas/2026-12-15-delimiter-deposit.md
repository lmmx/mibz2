claim: decoder-composition--delimiter-deposit
by: codex
outcome: done
evidence: [working producers, checks and measurements](https://github.com/lmmx/mibz2/tree/7573a6122ba2df95c309340953ded4eb7034e479/research/composition-probes/delimiter-deposit)

One literal bitmap yields eight-symbol groups of dense nonzero ranks
and the widths of the preceding RLE2 digits. Independent lookahead
replaces carried partial writes. The existing MTF and gap consumers
can read the result. A third build fuses the rank lookup with scatter.

On the 233-block Open tape, supplying the dense pairs for free gave
0.8280 [0.7274, 0.9425] of gap for the joined stage. Charging for the
producer brought this to 1.1785, then 0.9845 with lookahead. Lookahead
repeated at 0.8920 [0.8311, 0.9574] of stock and 1.0074 [0.9432, 1.0759]
of gap. Removing the event rewrite doubled scatter cost and gave
1.0579 [0.9994, 1.1199] of gap overall. Neither lookahead screen met
both the 5% stock saving and the favourable gap estimate.

All builds matched 209,697,662 rows, 755,021 strips and 26,567,581
edges. Each passed 523,076 delimiter cases and 13,100 differential
decoder cases including errors. The private x86-64 overlay needs B5
before reuse. Stop at the charged stage. No end-to-end claim, queue
request or production change.
