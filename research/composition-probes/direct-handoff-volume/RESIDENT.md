# Release of scratch is visible on both sides of the shrink

After the workers leave, the caller drops the carried state, shrinks
the destination and returns through the last scratch destructors.
On ×4 the first and third intervals lose at least **18.17 and
31.25 MB** of resident data respectively. At the middle step,
123.51 MB of address space disappears with zero net change in RSS.
The caller later frees a vector covering 838.80 MB of resident pages.
Only the first three intervals are inside the API.

[Prediction](RESIDENT-RULE.md) at `3b0f7c218` ·
[Check and reproduction](resident/README.md) ·
[All 144 snapshots summarized](resident/smaps.txt).
The original and [T](T-CHECKS.md), normal and JCC32, each ran once
per file on the untimed Linux fixture. All 16 complete public
outputs matched the independent references. No addresses, elapsed
or CPU measurements from this machine. No i9 resident counts inferred.

## A census at the caller's boundaries

MB are decimal. The intervals enclose the resident bytes that
lay on ranges present before and missing after each operation.
Use the smallest lower and largest upper bound over the four runs.
The bounds for private dirty bytes were identical on these ranges.
An unmap followed by reuse at the same address can be invisible.

| File | State drop | Shrink, address space | Last interval, address space | Last interval, resident |
|---|---:|---:|---:|---:|
| ×1 | 13.16–17.37 | 30.88 | 48.00–49.72 | 27.54–28.86 |
| ×4 | 18.17–23.60 | 123.51 | 53.22–55.80 | 31.25–32.55 |
| Held 256 | 19.25–28.93 | 30.81 | 80.70–92.64 | 56.19–65.09 |
| Distinct 3,532 | 26.56–36.78 | 441.04 | 110.65–121.89 | 68.69–75.74 |

The larger final release on the held prefix than on ×4 is real
in these observations even though that output is smaller. Every
within-run last interval exceeded the corresponding state drop.
These findings and all the numerical scratch forecasts held.
Keep these drops in the between-block ledger as separate sources
of serial work. Their timing and causal shares of the roughly
[2 ms historical effect](LIFETIME.md) remain unknown. T removes
nine thread starts while leaving these drops in the same places.

## Minor faults

The excess is relative to the number of 4 KiB pages for the length
at a page boundary. This is an accounting reference. Reuse,
the allocator, stack activity, snapshot code and the initial page
offset can all affect it.

| File | Nominal pages | Minor faults | Excess |
|---|---:|---:|---:|
| ×1 | 51,197 | 64,087–64,754 | 12,890–13,557 |
| ×4 | 204,786 | 220,480–220,883 | 15,694–16,097 |
| Held 256 | 45,484 | 72,230–74,920 | 26,746–29,436 |
| Distinct 3,532 | 652,149 | 685,979–689,043 | 33,830–36,894 |

Each ×4 excess stayed below twice its corresponding ×1 excess.
At ×4 only 112–120 faults preceded the post-reservation sample
and none followed the post-epoch mark through API return. The
entry calibration and all nine inner observation intervals had
zero measured faults on all files. No major faults, swap or
anonymous huge pages in the captured records. All fault predictions
held. This does not allocate every fault to a particular object.

## What the maps cannot show

In every ×4 case an unchanged destination pointer spanned the
initial 962,315,200 bytes and the final 838,800,784 bytes at
their respective boundaries. Initially at most 16 KiB could be
resident. At epoch completion the lower bound on private dirty
bytes on whole payload pages could be as low as 714.35 MB,
because the map includes the as-yet untrimmed suffix. On the
shrink, RSS bounds for the disappearing 123,514,880 bytes are
0 and 123,514,880. The group RSS did not change. Both the
whole-payload dirty and the ≤1 MiB resident shrink forecasts are
**unresolved** on all four. The separate [presence experiment](PRESENCE-RULE.md)
tests the destination with finer observations. Its results must
stay separate.
