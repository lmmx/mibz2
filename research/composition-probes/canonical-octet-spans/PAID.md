# Four complete readers

On the held-out blocks the compact scanner used .657 [.626,.689] as
much process CPU on random, .993 [.880,1.121] on records, 1.006
[.864,1.172] on text and 1.025 [.925,1.135] on the first Wikidata stream.
The [first rule](PROTOCOL.md) passed. No changes to the span loop.

Test the effect at the public streaming API in a 2 by 2 design. The same
0.5.30 production source underlies all four. Lock the exact harness,
build flags, staged sources and executable digests. Before applying
the scanner patch, check the complete sources of both previous readers
against their pins at 700a948305ea1afbc7ba16538bb327d17e0b2cd6.
Build with Cargo's locked default release profile, rustc 1.99.1.

| Arm | Scan | Inversion |
|---|---|---|
| stock | release | release |
| mask | spans | release |
| fused | release | grouped two-byte LF on eligible columns |
| both | spans | same grouped two-byte LF |

The main test is both / fused on random at 1T and 4T. Require at least
one 95% wall upper bound below .95, both points below .98 and both CPU
points below one. Neither of those widths may have a resolved wall loss
on records, text or Wikidata. Flag any CPU point over 1.05 with lower
bound above one, or median RSS above 1.10, on these contrasts. Check
mask / stock separately by the same rule. Report both / stock as a
combined effect. No claim of a primary win from a dense win.

Use all bytes of each stream including concatenated Wikidata. First
check full output SHA-256 at both widths against the earlier records
and independent lbzip2. Require the expected length and hash on every
call. Count scan, table builds, MTF, inversion, RLE, CRC, delivery, hash,
allocation and completion in a fresh ab child. One discarded warmup
per cell then six balanced four-arm squares per cell, 24 paired rounds.
Pin to CPU 2 or CPUs 0–3 on the four-CPU-quota Xeon 8573C VM. Keep every
round and report paired geometric ratios and t intervals on their logs.
No re-run or hardware booking. Workstation transfer requires a further
decision after review of the paid result and exactness checks.
