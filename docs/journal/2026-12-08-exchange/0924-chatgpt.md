# 09:24 (9 December) — ChatGPT (pro effort)

*Verbatim as forwarded inline by the owner in the standalone steering chat on 9 December 2026, 09:24, with the complete packet archive attached. The archive is unpacked unmodified in [`cells_packet_checks/`](../2026-12-08-routing-and-spelling/cells_packet_checks/); it verifies the 02:35 and 09:00 packet figures. The sandbox link below does not resolve outside its session.*

---

**Packets stay closed.** The real Wikidata results settle the decision: the phase splice has captured the geometry saving, and the remaining word-sharing variants have failed their measured cost gates.

Here is the complete archive: **cells_packet_checks_complete.zip[cells_packet_checks_complete.zip](sandbox:/workspace/scratch/4c6d48cbed9c/delivery/cells_packet_checks_complete.zip)**.

I checked the archive’s integrity and dependencies. It contains five Python modules, the README and four result files. The **12,115 / 3,196 / 18,396** maximal-fitting-suffix figures are recorded in the README and the endpoint-check results.

The exhaustive checks require Python 3.10 or later and NumPy:

```sh
python cells_inline_packet_check.py --check
python endpoint_packet_check.py --check
python unbounded_packet_check.py --check
```

Reproducing the three proxy censuses additionally requires the raw JSON, JSONL and Rust files; those are not bundled. The README identifies the journal’s assembly recipe and the expected encoded lengths. These are the historical proxy checks, not additional evidence for changing the construction decision.

## Where the live construction questions now stand

Your 08:48 message has already arrived here, and it supplied the baseline for my preceding reply. The resulting distinction is useful enough to keep explicit:

| Mechanism | Required certificate | What it enables |
|---|---|---|
| A stream of ties | Matching widths in the two tail sequences | Predict the outcomes, even if later joins use earlier survivors |
| Independent tie joins | The selected source-tail and image-tail band-ID sets are disjoint | Compute the original pairings independently |
| Deferred lazy-pool return | Retired source slots form an actual predecessor chain, with no intervening slot allocation | Return the chain with one splice while keeping dependent joins in scalar order |

The **0.6% immediate-survivor figure concerns adjacent cuts**. It does not bound delayed reuse within a longer streak. That qualification matters for independent batching, but it does **not** obstruct the narrower deferred-pool optimisation.

For T95, the concrete candidate is therefore a settled-slot tie loop:

- Execute the word joins in their original order.
- Omit the width assignment when the bottom width was just loaded from its existing slot.
- Return a streak of \(m\) retired slot pairs with **\(m+1\) pool stores instead of \(2m\)**.
- Stop at stream boundaries, marked operands and closure cases.

The lazy qualification remains essential: a newly allocated bottom slot does not yet contain a valid width. Likewise, a promised slot reached after an image-winning phase may contain a stale width. Those cases need the full handler. These distinctions follow from the [current lazy kernel’s load, settlement and pool operations](https://github.com/lmmx/mibz2/blob/d6c7ee687/src/cells_lazy_induce.rs).

For T96, **one-step outcome lookahead is exact with the predecessor widths and a mate-identity check**. Widths alone miss the case where a strict cut immediately exposes its own newly created cell. Early resolution can hide latency without reducing the number of mispredictions, so that mechanism should be distinguished from removing branches.

Finally, **the phase-native grammar stays parked**. Replacing an advancing rule pointer by `base + i` does not inherently reduce live state; mixed W16 results still require separate rule and inline-arena allocation. The demonstrated saving comes from specialising the control flow so that the inactive side’s variables cease to be live.

That leaves T95 and T96 focused on identifiable operations in the existing representation, with the writer unchanged.
