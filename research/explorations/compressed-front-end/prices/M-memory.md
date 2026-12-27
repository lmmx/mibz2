# Can two lanes keep the memory rule?

The frozen rule (`J-protocol.md`): stop and report if J's peak is above shipped's by more than 5% on **any** input. It fired on the first candidate and fires on the repaired one (`../join/README.md`). It is not moved here.
Counts of allocated bytes, not times. Medians of three runs (one with one worker), so give or take a few per cent at 4 and 10 workers.

## Asked first: large full blocks with a tiny one behind each

Two lanes do not count such tiny blocks for the pool's window, so twice as many full blocks may wait behind a slow one. `join/tests/memory_wiki.py`, five runs, at 1, 4 and 10 workers, repaired J against shipped: +1.0, -0.5, -0.1% with the slow block and the tiny ones; +1.0, -1.6, -2.8% without tiny ones; +1.0, -1.6, -3.4% without the slow one.
**No breach.** The likely reason, not shown: shipped lets a tiny block have any buffer, so all its waiting blocks come to hold a full one's room.

## The option of the repair: never pair a block of 4 million bits or more

`join/patches/option-long-blocks.diff`, not in the candidate. Against shipped, at 1 / 4 / 10 workers:

| file | repaired J | with the option |
|---|---|---|
| base64 text | **+6.2 / +13.5 / +10.0** | +0.7 / +0.4 / +3.9 |
| base64, 24 blocks | **+6.3 / +7.2** / +0.6 | +0.7 / +1.2 / -2.6 |
| random bytes but one value | **+8.7 / +15.3 / +8.1** | +3.2 / **+8.4** / +3.8 |
| the same, every second block with all 256 | +2.9 / +4.0 / +3.1 | +2.9 / +2.8 / +4.1 |
| made: small full blocks and tiny ones behind a slow one (13 to 46 MB in all) | +3.7 / **+10.1 / +35.5** | +3.7 / **+6.7 / +29.6** |
| made: tiny blocks of 900,000 rows | **+7.3 / +5.1** / +2.4 | **+7.3** / -1.4 / -1.8 |
| made: 60 letters, short blocks with large plans | **+8.2** / -1.2 / -1.6 | **+8.2** / -1.2 / -3.1 |

- It mends the one ordinary kind of file that breaks the rule, base64 text. No block of the corpora that a lane reads is so long, so it should change none of the prices.
- **It does not meet the rule as written.** What is left on the made files has, by reading, two sources. With one worker the first block's plan waits while the second is planned: 6 MB where a plan is large, and the length of the compressed block does not say how large it will be. And in the file of small blocks the tiny ones do not count for the window, so twice as many blocks wait.
- One lane (J1) is at most +5.0% by medians on the files of this table, and under the other frozen line: 585 thousand cycles saved a block where 600 were asked.
- **Corrected after the last reader: J1 breaks the memory rule too**, on files that are not in the table. At one worker, where nothing varies: this machine's `openssl` program at level 1 +6.4%, level 1 blocks of 20,000 bytes with and without all 256 values by turns +5.7%, the same of 8,600 bytes +9.4%.
  By reading, a worker holds 266,136 bytes for the lanes and the dense front beside the shipped reader's buffers, whatever the block's size; at level 1 a worker holds some 4 MB in all. J does the same and more: +5.8 to +11.6% on seven programs and libraries at level 1, +12.3% on 3 MB of source text at level 9. **The option above mends none of these**: no block of a level 1 to 3 file is so long.

**So neither arm passes every frozen rule, and ordinary small files are among those that break it.** Either the owner of the rule decides on the breach, or a new candidate mends it and is checked again: `N-memory-forecast.md`.
