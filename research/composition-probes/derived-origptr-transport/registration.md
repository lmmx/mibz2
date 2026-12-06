# Registration: derived-column primary-index transport as a production property

Investigation `decoder-composition--derived-origptr-transport` (derived-BWT campaign lead 8,
`docs/journal/2026-12-05-algebra-of-computational-structures/derived-bwt-campaign-opportunities.md`).
Frozen 6 December 2026 before any code or data. Master pin at freeze:
`origin/master` at acquisition.

## Question

Theorem 4 of
[extended derived BWTs and the primary index](../../../docs/journal/2026-12-05-algebra-of-computational-structures/extended-derived-bwts-and-the-primary-index.md)
states that for **any** column `L` and **any** `origPtr`, the derived column at a context `w`
together with the transported pair `(π_W, δ_W)` reproduces bzip2's output, with one fallback
(`r₀`'s cycle misses the section: emit `r₀`'s own necklace). Its checks were a Python model
compared with a Python walk. This investigation turns the statement into a Rust property test
whose oracle is **libbzip2 1.0.8** (the `bzip2` crate's bundled source, the repository's oracle),
on streams written by the repository's own block writer (`tests/common::craft`), so that any
derived path proposed for `src/` has a test it must pass first.

## Contract (the derived path under test)

A standalone, `#![forbid(unsafe_code)]` reference implementation in this directory:

1. From `L` alone: stable LF, its inverse, `F`.
2. Section `W` = rows whose infinite forward word begins with `w`.
3. Each `W`-row's outgoing return word (bytes up to the next `W`-row on its cycle; the whole
   cycle when it meets `W` once). Derived letters = distinct complete return words ranked by
   `r·w` as strings.
4. Derived column `L_D[k]` = letter of the word *entering* `W`-row `k`. The derived decoder sees
   only `L_D`, the letter dictionary and `(π_W, δ_W)`: it builds its own stable LF from `L_D`,
   walks forward from `π_W`, spells letters, drops `δ_W` bytes and keeps `n`.
5. Transport: LF backwards from `origPtr` to the first `W`-row, at most one lap.
   Not found: fallback, the plain cycle of `r₀`.
6. RLE1 as libbzip2 applies it; `origPtr ≥ n` and a block ending inside a run are rejections.

## Exactness rule (decision rule)

For every case, all of:

- **E1 (oracle).** A stream is written for `(L, origPtr)` whose block and stream CRCs are computed
  from the *derived* path's output (not the reference walk's). libbzip2 must accept it and return
  exactly that output, or reject it exactly when the derived path rejects.
- **E2 (walk).** The derived path's pre-RLE1 bytes equal the plain T-vector walk's.
- **E3 (theorem internals).** `W` is a contiguous interval; the derived `F` is non-decreasing;
  the derived decoder's own stable LF inverse equals the first-return successor; `δ_W` is less
  than the outgoing word length at `π_W`; every derived necklace is primitive.
- **E4 (validity).** The fallback (disjoint) case occurs only on columns that are not the BWT of
  any block (cycles not all copies of one necklace).
- **E5 (real encoder).** On blocks written by libbzip2's encoder (`bzip2` crate), including
  periodic blocks `x^q`, the derived path reproduces the input from the encoder's own `origPtr`
  for every tested context, and the copy index the encoder names is recorded.

Any single failure is a **FAIL** of the theorem's production statement on that case class: it is
recorded with the minimal witness and not patched around. All pass: **PASS**, the test is the
gate a derived `src/` path must pass (it is then re-pointed from the reference to that path).

## Suites (fixed before data)

- **S1 exhaustive:** every column over `{0,1}` of length 1–10 and over `{0,1,2}` of length 1–6;
  every `origPtr` in `0..=n` (n = out of range); every context of length 1–2 over the alphabet,
  absent contexts included. Bytes 0–2 make RLE1 count bytes small, so runs complete and
  end-inside-run rejections both occur.
- **S2 random:** fixed seeds; 4,000 columns of length 1–4,096 over alphabets of 2, 4, 16 and 256
  bytes, skewed, half malformed (random `L`), half valid (BWT of a random or periodic block,
  random copy as `origPtr`); 4 contexts each of length 1–6, drawn from the block (present) and
  random (often absent).
- **S3 real encoder:** libbzip2 `compress` at level 1 on periodic blocks `x^q` (|x| 1–40,
  q 2–64), on text and random inputs; the column and `origPtr` read back with the repository's
  public scanner and MTF stage.
- **S4 corpus (optional):** the frozen held-out Wikidata blocks if the corpus is present
  (SHA-256 as in the derived-column routing registration); contexts = the 8 most frequent
  trigrams per block. Absence is recorded, not a failure.

## Budget

At most 4 agent-hours and 30 CPU-minutes of test time in this container. No workstation or
hardware queue; this is an exactness question and a VM answers it. No `src/`, root `Cargo.*`,
`tests/` or `bench/` edit: the test reuses `tests/common` read-only by `#[path]`.

## Records

`findings.tsv` (append-only, one row per suite run with counts), `run-output.txt` (raw), the
crate (`Cargo.toml`, `src/`, `tests/`), and one delta.
