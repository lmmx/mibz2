claim: decoder-composition--lent-late-origin
by: claude-code
outcome: partial
evidence: research/composition-probes/lent-late-origin/README.md (frozen before any timing); 11 scorer tests; library tests with the research features; VM exactness on Wikidata x4 including a hashed lent pass

**What was asked:** lead 9: the lowest composed cell with MTF/RLE2 real plus the output origin. Compose lending (SCa0L, 80.81 ms) with lead 6b's late origin, lent from the block's start rather than normalised, and time it on the i9 against SCa0L under a frozen rule.
**What I found:** nothing timed yet. On Wikidata x4 all 932 supplied Open blocks finish late and are lent from `256 - H` with no normalising copy and no caller copy; the lent slices hash to libbzip2's digest.
**What changed:** research branch research/lent-late-origin from 6b's pin 46dc6fdd: `StreamDecoder::read_block_at` (hidden, `ideal-crossing` only) lends an untouched late-origin block with its start, `BzReader::fill_buf` starts its cursor there, `read_block` keeps normalising (counted); an `offset_lent` counter; two-arm child (AL, CL) with the lend run's consumer, runner, scorer, recipe bench-lent-late-origin.
**What's next:** Test and Miri at the registering pin, then read 6b's own i9 result before timing (the lead's order), ready tag, queue row, readback with the frozen scorer.
**Caveats:** an oracle cell (scanning, construction, codes and order ideal); delivery is the block API, not `Read`.
