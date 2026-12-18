# 2026-12-14: post-0.5.26 revisit — pool and first-touch composition

Owner requested this ChatGPT response be recorded verbatim for a discussion at around 15:00 GMT, after the 0.5.26 release. This is a deferred discussion note, not an instruction to change the current release plan or a validated performance result.

---

**Yes, in a specific sense — but it's an architectural limitation rather than the release pipeline withholding an already-proven optimisation.**

All three discoveries are intended for 0.5.26. However, first-touch and the whole-block pool are currently being deployed as alternative execution paths, rather than combined within the same path.

## What 0.5.26 currently intends to ship

| Optimisation | Streaming path | Pool path |
|---|---:|---:|
| OSF | Yes | Yes |
| First-touch assembly | Yes, via `decode_parallel` | No |
| Whole-block pool | No | Yes |
| Pinned-4 retune | Yes | Not applicable |

I checked [#3317](https://github.com/lmmx/mibz2/pull/3317) and the combined release screen [#3324](https://github.com/lmmx/mibz2/pull/3324). This separation is intentional.

**The missing combination is pool + OSF + first-touch.**

That combination hasn't been physically validated. It might be faster, but the additional first-touch helper could also compete with the nine pool workers.

## What I would do

I wouldn't interrupt 0.5.26 for another lengthy research campaign. However, I would explicitly establish whether first-touch can improve the pool's output delivery, so this opportunity isn't forgotten once the release ships.

In particular, if the production pool falls substantially short of the research throughput, that's where I'd investigate first.

There is a distinction between **shipping all three discoveries** and **extracting their maximum combined performance**. We're currently doing the former, but we haven't established the latter.
