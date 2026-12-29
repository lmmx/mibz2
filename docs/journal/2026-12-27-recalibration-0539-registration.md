# 0.5.39 §5c worker-count sweep, registered before data

Claim `release-0-5-39`. Candidate `2f3ac8b45dab3e743fa06650f25617b37aac66a8`, base v0.5.38 (`d89d109f5d5f2458df3f8b4fb45db764ed0a9d83`).

`bench/release_inputs.py` classes `src/` as worker-cost inputs, and #4027 and #4111 both change it, so 0.5.38's sweep at `1167b7d6` does not carry over. #4027 is the one that matters here: the streaming reader's workers now build Open's first pass in the front, with 5% to 6% less CPU time from 8 threads up. That changes the workers' cost against the scanner's, which decides the best count.

## Run

`bench-recalibrate-0537-r3`, unchanged, at the candidate, with the design, references, families, rounds, settle and rule of `2026-12-25-recalibration-0537-r3-registration.md`. `src/parallel.rs` is the same file in v0.5.38 and the candidate, so its references are still the shipped trims.

The recipe builds the decoder of the commit it runs at. (Amended below: the signal names a later master commit, not the candidate itself.) One attempt. An adoption or a VOID family stops the release for an agent; it is recorded, not re-run.

## What it does not cover

Whole-output `decode_parallel`, where #4111 acts, is not in this sweep: it has no trim. The sweep starts at 4 threads.

## Prediction, recorded before the data

This is a judgement from the earlier runs, not the contention model's output.

- Nothing adopts, and every count keeps its reference.
- Cheaper workers should favour fewer of them. The likeliest exception is therefore one worker less where the scanner sets the pace, from 10 threads up. I expect each such neighbour within 2% of its reference on Wikidata x4, moved towards the smaller count since `1167b7d6`.
- 4/16 at 6 pinned threads stays 3% to 5% faster on Wikidata x4 and is refused again on text or random.
- At 10 pinned threads 7/28 stays slower than the shipped 6/24 on Wikidata x4.

## Amendment, 27 December 2026, before any data: the inputs are checked first

#4113's run stopped at 10:48 UTC today, before any timed call, because its text was not the registered bytes. `ab gen` could not read the pinned commit, v0.5.22's `88178376`, from the workstation's clone, and used the working tree instead with only a warning. This recipe had the same fault and no check: it would have spent its one attempt on another text.

- **Change.** `bench-recalibrate-0537-r3` now compares Wikidata x4, text and random with the SHA-256 of its runs at `24c75b11` and `1167b7d6`, which had the same three files. On a mismatch it fetches the pinned commit into a scratch repository of its own and generates again. If any file still differs it stops before anything is timed.
- **Unchanged:** the arms, references, families, rounds, settle, rule and predictions.
- **The signal** names the master commit that carries this change. Its `src/`, `Cargo.toml` and `Cargo.lock` must be those of the candidate `2f3ac8b4`; the holder checks that before signalling.
- **Tested** on a cloud machine in a clone without the pinned commit. The recipe's own input steps ended with the three registered files and left the clone's history as it was. With the fetch made to fail, and with a damaged Wikidata file, they stopped with an error.

**Correction, 27 December 2026, 13:20 UTC, before any data.** The amendment says that this recipe "had the same fault". There is no evidence of that. #4113's `run.sh` runs `git init` in each source tree it stages, so its `ab gen` looked for the pinned commit in an empty repository, not in the workstation's clone. This recipe builds in a worktree of that clone and shares its objects, and its two earlier runs read the pinned text. What it lacked was the check, which stays. The signal names `f99083469699d6a27f58e9c2e458e846f1efad4b`, whose `src/`, `Cargo.toml`, `Cargo.lock` and `.github/ci_scope.py` are the candidate's.
