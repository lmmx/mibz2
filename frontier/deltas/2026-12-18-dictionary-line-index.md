claim: dictionary-line-index
by: claude-code
outcome: done
evidence: research/explorations/dictionary-line-index/DESIGN.md (kill before code), rival.py, results/rival-{wikidata,text,runs,records}.tsv; backward search at 23243836 (#3689); frontier/dead-ends.tsv row

**What was asked:** owner prototype batch 3, item 2: an exact newline index from each block's Program tape, used as backward search's exact path for the blocks it cannot certify. DESIGN.md had to price the rival first (backward search certifying the count bytes itself) and kill the claim before any code if the rival was exact and cheaper.

**What I found:**
- **The rival is exact and far cheaper, so the claim is killed in DESIGN.md. Nothing was built.**
- Backward search leaves a `\n` block uncertified only where a `0x0A` in `T'` follows four equal bytes, which may make it an RLE1 count byte. An exact local parse settles each such row from the BWT it already holds:
  - walk back by LF to the nearest certain run start (a byte that differs from the one before it and does not follow four equal bytes), or to `orig_ptr`;
  - replay RLE1's decoder forward from there;
  - add the count after any aligned `\n\n\n\n` with one Ψ step.
- **Measured on each block's rebuilt `T'`.** For every block, the parse's formula is asserted equal to `bzip2`'s newline count. On Wikidata the rebuild reproduces backward search's own figures exactly: 15,730 `\n` in `T'`, 15,619 true, 37 of 233 newline blocks uncertified.
  - Wikidata: 111 ambiguous rows across those 37 blocks. All 111 are real count bytes (runs of 14), and every walk is 5 LF steps.
  - Text: 17 uncertified blocks, 35 rows, walks of 5–6 steps.
- **Projected cost for Wikidata's 37 blocks** (about 3k Ir an LF step on backward search's 512-record snapshot index):
  - the parse: about 2.3M Ir;
  - the tape: 189M with front's runs reused;
  - the decodes the parse replaces: 377M.
- **Whole exact line count, against backward search's route:** about 0.66 with the parse, 0.83 for the tape as registered.
- **The one case that favours the tape:** a block with more than about 240 ambiguous rows, under a per-row walk. Only the synthetic `runs` corpus has one (328 rows, and no newline in its output at all). Resolving on intervals, or capping the walk with decode as the fallback, bounds it.

**What changed:**
- research/explorations/dictionary-line-index/: DESIGN.md, rival.py and results/.
- frontier/dead-ends.tsv: one row.
- The claim is marked done (`done_when`'s kill branch).
- No branch, feature, `src/` change or queue entry.

**What's next:** the exact parse belongs to backward search's own next iteration (its README's "tighter rule"), on paths claim `backward-search` owns. These results are its inputs: the formula, the sync rule and the measured walk distribution. The same rule may also lift the 12-of-52 `let ` certification on text, where Rust indentation is coded as `"    "` plus count byte 0x20. That route is broader than this kill.

**Caveats:**
- The parse's price is a projection from instruction counts on backward search's index; it was not built or timed.
- `T'` was rebuilt with libbzip2's RLE1 rule, not read from the BWT. It matched backward search's measured counts on Wikidata exactly.
- R2-C3's claimed 431/431 exactness for the tape was not re-checked, because the tape was not built.
- The swept-f corpus and the VM and i9 runs were not done, because they would time a route the design stage killed.

**Incidents:** none
**Utility:** 2 | closes lane (c)'s last construction route for line counts at design cost, and hands backward search a measured exact rule for its uncertified blocks.
