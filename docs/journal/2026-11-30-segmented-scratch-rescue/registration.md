# Segmented scratch arena rescue: physical i9 adoption under the memory-gain rule

Frozen before any data on this candidate (claim `segmented-scratch-rss-trim-rescue`; RULES C1a, C6;
C2 never relaxed). The candidate replaces `SegScratch`'s 512 independent `Vec<u8>` buffers with one
flat arena of 512-byte chunks, sized to the bound `(ns + n / 512) * 512`, and caps `TVector`
reserve growth at 900,008 entries instead of letting `Vec::reserve` double past a level-9 block.
It is the stopped prototype `e377971c` cherry-picked unchanged onto master `a176654b`. The earlier
registration's Gate 3 STOP (`docs/notebook/2026-11-29-segmented-scratch-gate3.md`) stands; none of
its data, nor the dissection's, is evidence here. The bar is `PERFORMANCE-POLICY.md` §2, "A memory
gain is a gain", measured on the target machine rather than the VM ratio bars that failed.

## Pair and inputs

The recipe pins the PR head with its ready tag; the base is its master merge base
`a176654b8c45a3b6c811d9f7d4dea962987cd507`, passed as `--base-ref`. The decoder inputs (`src`,
`Cargo.*`, `build.rs`, `examples`, `.cargo`, `rust-toolchain.toml`) may differ only within
`src/bwt.rs`, `src/runs.rs`, `src/coop.rs`, `src/trace.rs` and `src/parallel.rs`. Each commit's
default release `ab` is built in its own target directory with the pinned compiler 1.99.1, baseline
codegen (no `RUSTFLAGS`, no profile overrides); the binaries must differ. The machine is the
unrestricted i9-10900K (10 cores, 20 CPUs) with no CPU quota.

**Allocator and THP are recorded, not tuned.** The bundle archives
`/sys/kernel/mm/transparent_hugepage/{enabled,defrag}`, the khugepaged settings, the glibc version
and the environment. `GLIBC_TUNABLES` and every `MALLOC_*` variable must be unset: the run measures
the default glibc allocator, whose mmap threshold the decoder's 4 MiB chunks ratchet (claim, finding 2).

Inputs: the registered Wikidata x4 stream (SHA-256
`0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e`) and the base harness's
`ab gen` corpora at scale 8. Each arm is checked against libbzip2's length and SHA-256 at every cell
before timing, and every timed row's length, hash and termination are validated.

## Cells and method

Unpinned (the whole machine available), the public `mibz2` decoder at the stated thread count:

| class | corpus | threads |
|---|---|---|
| primary | `text` | 1, 4, 8, 10 |
| primary | `wikidata` x4 | 1, 4, 8, 10 |
| secondary | `records`, `random`, `pattern`, `runs`, `onebyte` | 1, 8 |

18 cells, 16 paired rounds, eight in each arm order (base first on even rounds), a deterministic
shuffled cell order per round, a fresh process per decode, 100 ms prespin, 2 s settle and a 1.5
busy cap. Ratios are head/base: wall and peak RSS (`ru_maxrss`) as paired geometric means with a
two-sided 95% t interval over the 16 pairs; medians of each arm are reported.

## Decision

PASS requires every gate:

1. **Primary memory gain:** on `text` at 1 or 8 threads (at least one of the two), the paired RSS
   ratio's 95% interval lies wholly below 0.900. `text` 4 and 10 are reported, not scored for gain.
2. **No primary loss:** no `text` or `wikidata` cell has a wall interval wholly above 1.000.
3. **Bounded secondary losses:** every secondary cell's wall point estimate is at most 1.050.
   (The narrow `random` exception needs a primary speed gain and does not apply.)
4. **No memory growth:** every cell's RSS point estimate is at most 1.100.

A valid failing run means STOP: record a scoped row in `frontier/dead-ends.tsv`. Per
`PERFORMANCE-POLICY.md` §2, a STOP caused only by gate 2 may be re-run once at the same commits;
if the primary loss shows again it stands. Wrong host, quota, allocator environment, binary
identity, decoder inputs, bytes, order or missing rows give no verdict. One independent C6 review
of this registration, the recipe and its tests precedes the ready tag.
