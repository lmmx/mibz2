# Adaptive permutation compression — independent software incubation

26 November 2026 · working title; not a published crate or decoder feature.

**Owner's revised investment criterion (30 November 2026):** bounded, independently useful experimental software may be incubated before a paid decoder win when a demonstrated desirable product or a precise, testable primitive has a named relationship to the [permutation atlas](../../frontier/atlas/README.md). This supersedes the 26 November admission restriction for incubation, not the existing library feasibility or decoder adoption tests. Preserve all scoped STOPs; no storage-only result is a decoder win. No open-ended general-purpose programme, root dependency or external release.

**Purpose:** reusable mathematical software for discovering, constructing, selecting and evaluating exact compressed representations of finite permutations. The library learns which representation fits the input and the operations requested, including the cost of finding and building it. The object is the permutation, not a compressed text or a particular inverse-BWT algorithm.

- [Persistent mathematical research programme](../../docs/journal/2026-11-30-permutation-research-programme.md)
- [Full research and application specification](DESIGN.md)
- [First swarm work item](../../frontier/claims/permutation-compression-incubation.toml)
- [Permutation-patterns discussion, preserved verbatim](../../docs/journal/2026-11-24-algorithm-level/permutation-patterns/chatgpt-response.md)
- [Ideal permutation structures](../../docs/journal/2026-11-24-algorithm-level/ideal-permutation-structures/README.md)
- [Earlier Nanda-inspired research-software survey](../../docs/journal/2026-11-24-algorithm-level/leads/research-software.md)
- [Standalone-crate precedent in reshape](../../docs/journal/2026-10-27-bz2-decoder.md)

This directory is reserved for the independent package, its documentation, tests and generic benchmarks. It must not become part of the root decoder's Cargo graph, API, releases or performance gates. The initial work item is a bounded feasibility slice, not permission to publish, create another repository, change root dependencies or commit to a permanent API.

## Running the equal-block experiment

This dependency-free Rust 1.90 crate provides exact bidirectional queries
through `Validated::new`, `build`, `adaptive` and `Map::query`. An explicit
out-of-range query returns None. Vectors may contain multiple cycles and may
be empty. The array and packed alternatives handle arbitrary u32 permutations.
A structural candidate requires aligned 64-row translations. Given a bijection,
testing every source interval certifies distinct, aligned destination blocks.
Each query then reads one block index and retains the input's six low bits.

Validation uses one bit per row rounded to u64 words. The array builders
materialise two directions in linear time. The packed form uses two word
buffers with a width of max(1, ceil(log2 n)). The structural form costs two
u32 entries per block. All forms provide constant-time forward/inverse queries.
The selector uses these executable payload sizes and probes up to eight
blocks before paying for the exact certificate. Rejection late in the scan
is charged to adaptive construction. No candidate allocates a rejected map.

The implementations are original, using standard array inversion, bit packing
and quotient/remainder indexing. The crate has no third-party dependencies.
The committed lockfile fixes the standalone benchmark build. See
[EXPERIMENT.md](EXPERIMENT.md) for the registered workload and
[RESULTS.md](RESULTS.md) for measurements and limits.

From the crate directory:

    cargo test --release --locked
    cargo run --release --locked --bin profile -- INPUT.u32le

Each file is an exact forward map in original coordinates, encoded as consecutive
little-endian u32 values. Length determines n. The optional application-side
exporter in the host repository's research/permutation-compression-data directory
generates the development and held-out files and records their digests. The
standalone profile executable needs only the exported vectors.
