# `decode_parallel_into` on the i9: repeat calls 10 to 15% shorter, and a slow fallback

23 December 2026. Claim `whole-output-provisioning`, arm (c). The registered result of `bench-decode-into-i9`: the
prototype of #3899 at `8b40c17c39d1bb819943cba56d3a5dc7820621f4` against v0.5.35 (`de62367f`). The rule and the predictions
were fixed before the run (`research/whole-output-provisioning/r4/` at that commit). **Nothing is merged into the
decoder or released.** This is about calls after the first. It is no evidence about fresh-buffer
throughput and no step towards 10 GB/s there.

## 1. The run

One attempt, 02:16 to 02:49 UTC, exit 0. 1,032 rows, none void: every output has libbzip2's hash, on the route and thread
count named. The bundle's SHA-256 matches its receipt, and the scorer at the pin gives the same verdict offline, byte for byte.

| question | class | figures, ratio to v0.5.35 |
|---|---|---|
| 1. is `decode_parallel` left as it was? | **UNCHANGED** | later calls 0.998 and 0.998 |
| 2. later calls | **MATERIAL** | Wikidata x4 **0.845** [0.843, 0.847]; 1,200 distinct blocks **0.895** [0.892, 0.898] |
| 3. first call | **NO COST** | 0.971, 0.975; 1.002 at 4 threads; a buffer used once 0.993, 0.997 |
| 4. six different files in sequence | **HOLDS** | 0.827, 0.823, 0.819, first lap, growth and frees charged |
| 5. small outputs | **RESOLVED** | 0.750 to 0.988, upper bounds at most 1.002 |
| 6. without `mremap` | **SLOWER** | x4 at 4 threads, first call **3.180**; six files at 4 threads 1.247 |
| 7. peak RSS | **WITHIN** | 907 MiB against 926 on x4 |

The build with branches aligned to 32 bytes, which never decides, agrees: 0.845 and 0.897.

By the registered rule 1 to 5 permit recommending the API for 64-bit Linux, and 6 does not permit it for other systems.

## 2. What each part costs, 10 threads

| | Wikidata x4 | 1,200 distinct |
|---|--:|--:|
| `decode_parallel`, a call | 138.2 ms | 231.6 ms |
| `into`, first call | 135.5 ms | 228.4 ms |
| `into`, later call | 116.9 ms | 206.8 ms |
| later call and free, ratio | 0.641 | 0.755 |
| `release()` at the end | 44 ms | 46 ms |
| process wall, six calls, ratio | 0.794 | 0.846 |
| CPU, ratio | 0.879 | 0.919 |
| peak RSS, `decode_parallel` and `into` | 926, 907 MiB | 1,059, 1,049 MiB |
| **held between calls, `decode_parallel` and `into`** | **68, 907 MiB** | **178, 1,049 MiB** |
| after `release()` | 58 MiB | 133 MiB |

- **The price is memory held between calls:** the largest output so far, plus the working memory, until `release()`.
- **The gain is far smaller at 4 threads:** 0.990 on x4 and none on the six files, inside the call. The free that is saved makes
  it 0.826 and 0.898 with frees.
- **The first call is not shown to be faster.** `decode_parallel` itself, the same code in the prototype's build, has a first
  call of 0.983 [0.974, 0.992] on x4. A few percent on first calls is within what a different build does.

## 3. The fallback

`plain` is the prototype with the memory that systems other than 64-bit Linux get: a vector. Its later calls gain as
much as the mapping's. Its first call at 4 threads took 632 ms against 199.

**Cause.** That route does not know the output's size, so the buffer grew three times. Each time the decoding threads were
joined, and one thread copied the finished prefix into a new vector. The first call has 325,000 more page faults
than `decode_parallel`'s, about 1.3 GB of pages, and peaks at 1,536 MiB against 933. `decode_parallel` grows its vector by the
allocator's `realloc`, which on Linux moves pages. The prototype's fallback had given that up.

**A fix, on the branch after the run, tried only on a 4-core VM.** The fallback now assembles into its kept vector with
`decode_parallel`'s own code. 8 paired rounds, 4 threads, ratio to v0.5.35:

| | first call or lap, as tested | fixed | later, as tested | fixed |
|---|--:|--:|--:|--:|
| Wikidata x4 | 2.152 [2.100, 2.206] | **1.009 [0.975, 1.044]** | 0.814 | 0.810 [0.787, 0.833] |
| six files, mixed | 1.166 [1.132, 1.201] | **0.918 [0.879, 0.959]** | 0.912 | 0.905 [0.873, 0.937] |
| text, 7.9 MB | 1.083 [0.987, 1.188] | 1.016 [0.934, 1.105] | 0.960 | 0.969 [0.931, 1.009] |

Peak RSS on x4 goes from 1,535 to 923 MiB. **The i9 class stays SLOWER:** the fix has had neither an i9 run nor an independent review.
Both columns are Linux with glibc. On macOS or Windows `realloc` may copy, for `decode_parallel` as for this, and nothing has been run there.

## 4. Predictions that missed

| quantity | predicted | measured |
|---|---|---|
| class 6 | NO LOSS | SLOWER |
| `plain`, six files at 4 threads, first lap | 0.97 (0.90-1.03) | 1.247 |
| `plain`, smallest first | 0.93 (0.87-1.00) | 1.002 |
| `into`, first call | 1.00 (0.98-1.01) | 0.971, 0.975 |
| `api`, first call on x4 | 1.00 (0.99-1.01) | 0.983 |
| text, later calls | 0.93 (0.85-1.00) | 0.750 [0.581, 0.969] |
| random, later calls | 0.95 (0.87-1.01) | 0.843 |
| held between calls after x4 | 0.90-0.95 GiB | 0.89 GiB |

`plain`'s first call at 4 threads, the largest effect of the run, had a rule but no prediction. The others were in their
ranges, the later calls (0.855 and 0.895 predicted) and the sequences (0.81) among them.

## 5. The API, for the owner to decide

```rust
let mut out = mibz2::OutputBuffer::new();          // allocates nothing
for file in files {
    let text: &[u8] = mibz2::decode_parallel_into(&file, threads, &mut out)?;
}                                                   // `text` borrows `out` until its next use
out.release();                                      // or drop it
```

The same bytes or the same error as `decode_parallel`, which keeps its contract. The type is opaque, so what it keeps can change
later. Growth never decodes a block twice. Three choices:

1. **Take the API to production acceptance.** With the fix above it needs a new B5 review of the changed code and an i9 check of rule 6.
2. **The same, for 64-bit Linux only.** The i9 result covers it as it stands.
3. **Leave it as research.**

I recommend 1: the call is worth having wherever a process decodes several large files, and one signature for all systems is simpler for callers.

**Not done:** a limit on physical memory, a run on real macOS or Windows, and Python bindings.
