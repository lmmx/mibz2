# Deferred placement on the i9: the reader pays for fine cuts

*One supplied-input diagnostic, frozen in [PHYSICAL.md](PHYSICAL.md) before any
workstation observation, run once at `4adb481e39bd2c1de8fbb383dee5d295a778abca`.
Read back on 13 December 2026. No retry, adoption or production claim.*

## Verdict

**SUPPORTED, strict reversal.** The primary interaction (R − G) − (W − J) has a
paired median of **179.55 ms [176.52, 183.45]** (order statistics 3 and 10 of 12),
against the 5 ms threshold. With fine cuts, gathering into the ordered loan beats
direct split traversal by 159.81 ms [157.05, 162.99]. With coarse cuts, direct split
traversal beats gathering by 18.98 ms (W − J = −18.98 [−20.07, −18.37]). Both flags
hold: SUPPORTED, and the strict reversal (third R − G positive, tenth W − J negative).

## Validity

- Receipts: started 09:13:59Z, ended 09:15:13Z, exit 0, on the i9-10900K.
  Bundle `deferred-placement/run-20261213T091403Z.tar.gz` at evidence commit
  `bd3e5cb9dbc0acbc45ac11ad14bdd0873a709df4`, SHA-256
  `d164922c7be960d642af7acff28724cef078855afa201dabcf775ef408ba99cd` (checked).
- `host.json`: pin as above, clean tree, all 20 CPUs, rustc 1.99.1, input
  `82f65ace…c29915`, libbz2 reference `3f075e30…65cdaf`, executable `005af0ad…481b22`.
- Full grid: 120 wall rows (12 rounds × 10 arms), `complete` names the pin.
  `supply.log` equals the pinned [supply.txt](supply.txt) byte for byte.
- Package temperatures: arm medians 50.0–52.0 °C, a 2 °C spread (void above 5 °C).
- Offline `physical.py score "$R" | cmp - "$R/outcome.txt"`, using the pinned
  scorer, reproduced the outcome byte-identically. The outcome is kept here as
  [outcome-i9-20261213T091403Z.txt](outcome-i9-20261213T091403Z.txt).
- Process VmHWM 2,523,616 kB. It covers all four supplies, arenas, preparation
  and the oracle, so it is not assigned to any arm.

## What the explanatory contrasts say

Arm medians (elapsed ms): E 31.75, K 71.09, U 215.97, F 218.58, S 217.72,
T 74.99, R 244.78, G 84.86, W 31.90, J 50.90. The 10 GB/s reference for this
input is 83.88 ms.

- **The reader's split fold is the cost.** U − E = 184.36 ms: splitting only the
  reader fold across the 3,992,660 fine pieces per copy (one thread) costs almost
  six times the whole direct decode. K − E = 39.37 ms: splitting only the worker CRC
  costs about a fifth as much, and nine workers share it. F − U = 1.98 ms: once the
  reader is split, splitting the CRC as well adds almost nothing to elapsed time
  (F − U − K + E = −36.77 ms), because the reader is then the critical path.
- **Gathering buys back the reader.** T (fine, gather) is 74.99 ms against F's 218.58 ms.
  The gather moves the split from the single reader to the nine workers, at about
  +2.4× IMC traffic (G 2.6 GB against R 1.25 GB per decode).
- **With coarse cuts there is nothing to buy back.** W (coarse, direct split) at
  31.90 ms is within 0.15 ms of E, the unsplit fine-order baseline, while J (coarse,
  gather) pays 19 ms for a copy it does not need. W also has the lowest IMC
  traffic (0.51 GB against E 0.76 GB).
- **The spelling order is a second-order cost.** S − F = −0.62 ms; R − S = +27.46 ms
  for row-sorted early pieces; G − T = +9.90 ms.

## Limits

Everything that precedes placement is supplied: entropy decoding, names, links,
order, the raw lap, counts, piece cuts and the island spelling program, built
offline from the actual completion. Nothing here is a paid speedup, and no
issue overlap was measured. The result says where a design that defers placement
must not put its cost: on the single reader, at piece counts in the millions. On
this machine and input, a deferred-placement design is admissible at roughly 193
pieces per large block, but not at about 9,000. The cut granularity has to be
chosen, or paid for, before the reader sees the pieces. Whether an issuer can
produce coarse cuts cheaply during acquisition is open; this run does not
address it.
