# Review of C4's code, before its i9 attempt

Read at 05c89112, whose `src/` is the candidate fbe15cbe, by a session that did not write C4. The
same session then made the corrections below, so those need a reader of their own.

**No unsound access and no wrong output found.** One claim in RESULTS.md section 3 was not true and
is corrected here; the tests that B5 asks for were missing and are added.

## The storage overlay (`prepare_words_overlay`)

`set_len(words)` is reached only when the tag names this allocation and this capacity.
- The tag is written only after `resize` has set all `words` bytes.
- It travels with the buffer through `Shelf::symbols` and is cleared when the buffer is replaced or
  lost: the reader's error paths drop the buffer, and the next `read` or `give_symbols` clears it.
- No writer in between frees and reallocates at the same capacity. `joined::head` and the compact
  reader only grow it, which changes the capacity, and nothing shrinks it.
- A refused block has lost its symbols. It reads them again from the input, and the call then stops
  overlaying.

## The direct claim (`try_claim_dst`, `take`, `try_direct_crc`)

- A destination is carved under the lock, once, only for the block at the front, and only when it
  fits. Blocks carved from `pending` wait in `ready_finish`, which every worker empties before an
  epoch ends. The bound on planned blocks is unchanged, because no block is planned while one waits.
- A failure after the claim cancels the attempt; the public decoder then decides the result.
- The speller writes only below `safe_top`, and the tape lies above it. What is unread is moved into
  the links, which hold four bytes a code against the tape's two, before anything is written there.
- The codes were bounded by `Program::edit`, as for the two-buffer route, and the length must match.

## Corrected

- **Lints.** RESULTS.md says the feature matrix is clean. `cargo clippy --no-default-features -D warnings`
  and the aarch64 lint both failed on two items that are unused without the rank front. Both now carry
  the attribute their neighbours have.
- **Misplaced comments.** Two new items had taken their neighbours' documentation, and one its
  `inline(never)`.
- **Same machine code.** The `.text` of `examples/ab` is byte-identical before and after, built at one
  path, so the registered patch still stands for this source.
- **The scorer** could not have read a returned bundle (it looked for file names the bundle does not
  have) and did not check that the evidence was final. It now uses the check of the 0.5.40 recipe.
- **The rule.** The registered rule is looser than the one FORECASTS.md froze first. Its verdict
  stands as registered; the scorer now also reports what the first rule says of the same samples.
- **Machine-code parity**, which the performance policy asks for, is checked in the dry run.

## Run

| check | result |
|---|---|
| unit tests at 05c89112 | 407 pass |
| three new tests: overlay tag, speller over its own tape, blocks claimed in and out of turn | pass |
| Miri, strict provenance: the overlay and the speller | clean |
| address sanitizer: `contiguous`, `out_tail_tour`, `allocation_tests` | 52 pass |
| 900 damaged streams against 0.5.41 (Wikidata, text, random) | same results; 260 of them also under the sanitizer |
| eight planted faults | all caught, one only after its test was strengthened (a block's own checksum not compared) |
| the recipe's dry run at 05c89112 | four arms built, 36 decodes match |
| the dry run again with the repaired scorer, registration ddc7eb7e922b | the same, and the machine code of both pairs differs only as registered |

**Limits.** Miri does not compile `src/joined` or run the pool, so those rest on reading, the
sanitizer and the differential runs. The dry run's decodes take the direct route only on a machine
with at least 8 physical cores; here the tests reach it instead.
