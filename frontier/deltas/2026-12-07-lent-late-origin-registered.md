claim: decoder-composition--lent-late-origin
by: claude-code
outcome: partial
evidence: ready/bench-lent-late-origin at 0059d1925741992c8ced5cffef8e862fce80e186 (Test 47742427153 and Miri 47742429816 green there); research/composition-probes/lent-late-origin/README.md (frozen before any timing); 11 scorer tests; library tests with the research features; VM exactness on Wikidata x4 including a hashed lent pass

**What was asked:** lead 9: the lowest composed cell with MTF/RLE2 real plus the output origin. Compose lending (SCa0L, 80.81 ms) with lead 6b's late origin, lent from the block's start rather than normalised, and time it on the i9 against SCa0L under a frozen rule.
**What I found:** nothing timed yet. On Wikidata x4 all 932 supplied Open blocks finish late and are lent from `256 - H` with no normalising copy and no caller copy; the lent slices hash to libbzip2's digest.
**What changed:** research branch research/lent-late-origin from 6b's pin 46dc6fdd: `StreamDecoder::read_block_at` (hidden, `ideal-crossing` only) lends an untouched late-origin block with its start, `BzReader::fill_buf` starts its cursor there, `read_block` keeps normalising (counted); an `offset_lent` counter; two-arm child (AL, CL) with the lend run's consumer, runner, scorer, recipe bench-lent-late-origin.
**What's next:** the i9 run of ready/bench-lent-late-origin at 0059d192, set after 6b's own result was read (NO-PLACEMENT-HEADROOM through Read, C/A 1.0045 [0.9842, 1.0252]); readback with the frozen scorer.
**Caveats:** an oracle cell (scanning, construction, codes and order ideal); delivery is the block API, not `Read`.
