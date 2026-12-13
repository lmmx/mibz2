# Persistent research — Substantive progress and the convergence checkpoint

*12 December 2026 · ChatGPT response, recorded at the owner's request. Response prose is preserved; interactive visualisations are transcribed into static Markdown.*

**Yes, substantively different as a research project — but not yet substantively different as a decoder that someone could use.**

And I think that distinction is becoming increasingly important. We have been quite enthusiastic about the intellectual development of Persistent I, but you are ultimately trying to invent a faster decoder, not simply accumulate an impressive body of mathematics.

If you stopped the researcher right now, I would not say that you had wasted the expenditure. But I also would not say that you had demonstrably moved closer to 10 GB/s in measured performance.

The question is whether the research has created capabilities that you did not previously possess, and whether those capabilities are sufficiently developed to be useful independently of the researcher continuing.

I've now checked the newly published Antigravity swarm results as well as the latest contributions from Persistent III. They make it possible to give a more concrete assessment than we could from the screenshots alone.

## 1. There is now some measurable computational progress

The most encouraging results are not necessarily from Persistent I itself, but from the researchers who have taken its mathematics and developed it further.

| Investigation | Concrete achievement | Faster than Open? |
|---|---|---|
| Shared path calculus | 44–58% reduction in preparation and evaluation time compared with the original two-stack evaluator | No, overall |
| Shared spelling | 158–210× fewer emission operations on the all-orders obstruction witness | Not established |
| Reverse span emission | 241× faster than the original reverse-byte research evaluator | No, overall |
| Static slice acquisition | 94% fewer rank requests | No, overall |
| Width-ordered closure | Eliminates all first-stage rank queries and match proposals | No, overall |
| Persistent III's segmented tour | Approximately 11% improvement against its matched Open control | Preliminary VM result |

These are executable results, not merely theoretical proposals. But the choice of comparison is absolutely crucial.

Making an experimental decoder six times faster is not particularly valuable if it originally ran twenty times slower than Open.

## 2. The most important new evidence

### The shared-action calculus has actually been built

The [Antigravity shared path and interval calculus investigation](https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-12-12-shared-path-interval-calculus.md) has now taken the two-stack mathematics and developed an executable calculus that uses the output buffer itself as shared spelling storage.

This is the development we were hoping for.

*Two-stack evaluation · threshold 16 · single-thread VM*

| | Time |
|---|---:|
| Original preparation + lap + evaluation | 2188.4 ms |
| Shared-action implementation | 1219.0 ms |

| | |
|---|---:|
| Temporary memory before | 149.56 MB |
| Temporary memory after | 4.25 MB |

*Exact output and CRC validation. This improves an experimental representation, not the shipped decoder.*

The implementation eliminates five full passes of the original evaluator and avoids a separate phrase-spelling buffer.

This is a **real new computational capability**.

Unfortunately, its construction and exterior traversal remain sufficiently expensive that the complete alternative is still uncompetitive with Open.

### The shared-spelling obstruction has been overcome constructively

The [solitary-side shared-spelling investigation](https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-12-12-solitary-side-shared-spelling.md) has established a closed algebra and implemented it in safe Rust.

On the hard witness developed by Persistent I:

| | |
|---|---:|
| Original forced spelling products | 899,858 |
| New emission operations | 4,285–5,686 |

This is not just a theorem promising that a better representation might exist. There is now an executable representation that escapes the obstruction in both construction and evaluation.

The difficulty is that real Wikidata still contains many width-one operations, and the dynamic-tree locator remains expensive.

The researchers have therefore identified transferring this algebra into the tree-free two-stack construction as a concrete next step.

## 3. Persistent III has produced an actual positive performance signal

This is perhaps the most relevant development to your question.

The [09:51 inverse-design result](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-08-exchange/interventions/2026-12-12-0951-inverse-meetings.md) reports a single-thread paid diagnostic using Open at width 16.

*Paid single-thread VM diagnostic · matched control*

| | Ratio |
|---|---:|
| Open control | 1.000× |
| Segmented tour with compact residual | 0.937× |
| Segmented tour emitting original words | 0.891× |

*Preliminary VM evidence, not an adopted production optimisation or a physical i9 measurement.*

I checked the [underlying paid timing rows](https://github.com/lmmx/mibz2/blob/12d5507aaeedc349670b2d10fdbaa901b0cfa8a0/research/inverse-floor/paid.tsv). There are five rounds, covering all 431 blocks, with scanning, construction, ordering, production, finishing and CRC/fold work recorded.

This is much closer to what you actually want to see.

It is not a huge breakthrough. It is not yet evidence of an equivalent gain on your i9 at full concurrency. But it is a positive performance signal against an existing decoder control, rather than merely an improvement to a slow mathematical prototype.

I would prioritise investigating this result.

---

## 4. If we stopped everything now, what would we actually have?

- ✓ **New executable decoder architectures**

  Two-stack inversion, streaming compilation, partial-map construction and shared-action evaluation.

- ✓ **Reusable computational machinery**

  Shared-slice algebra, output-buffer memoisation, zero-replay copy scheduling and exact width-ordered closure.

- ✓ **New adversarial test infrastructure**

  Valid compressed witnesses that expose expensive spelling, scheduling, placement and replay behaviour.

- ✓ **One preliminary positive speed lead**

  Persistent III's paid segmented-tour experiment.

- ○ **A materially faster production decoder**

  Not established by the evidence inspected.

- ○ **A new physical evaluation floor**

  Not yet established on the target hardware.

The important difference from the earlier mathematical relay is that much of the newly developed mathematics now has executable reference implementations, independent checks and measured economic boundaries.

You could stop the agents and retain these capabilities. They are committed research artifacts, rather than merely promising ideas inside a conversation.

## 5. What is still bothering me

Look at the actual outcome of several of the new swarms:

| Investigation | Remaining economic problem |
|---|---|
| Two-stack direct output | STOP against Open |
| Thick-span disclosure | Best width-16 constructor still 1.95× Open's construction time |
| Static slices | Complete research route approximately 11.3× Open |
| Width-ordered closure | Improved constructor still approximately 3.18× its Open comparison |
| Contact selection | Loses at every tested threshold |

These figures come from different VM screens and comparison boundaries, so they cannot be combined into one performance ledger.

But they paint a consistent picture.

We are getting better at solving problems that arise inside the new mathematical architectures. We are not yet consistently demonstrating that those architectures are economically preferable to the existing one.

That is a serious concern, particularly given the amount of inference you are purchasing.

## 6. What I would change now

I would introduce a **convergence checkpoint** before committing to any further expansion of the research collective.

I would want three concrete decisions:

- Can Persistent III's approximately 11% paid VM improvement be independently reproduced and survive a proper parallel comparison?
- Can the newly implemented shared-action calculus replace the explicit spelling machinery inside Open, rather than requiring adoption of the entire expensive two-stack constructor?
- Can any of the new output representations establish a meaningful evaluation floor below the existing oracle, with acquisition explicitly separated and all real evaluation costs charged?

These are sufficiently specific questions to turn the accumulated intellectual work into performance evidence.

If the answers are negative, I would want the researchers to use those results to reconsider the entire direction, rather than commission another twenty investigations into its individual components.

## My verdict

| | |
|---|---:|
| Established fully paid research reference | 151.92 ms · 5.52 GB/s |
| Established target | 83.88 ms · 10 GB/s |

I have inspected the latest committed swarm results and selected Persistent III receipts at master `4bc52d5`. I have not independently rerun them or audited every live research branch, so there could be additional progress not represented here.

But based on what is available, **the mathematical and executable state of the project has advanced substantially more than its measured production performance**.

I think we have moved beyond pure theory. We now possess several new computational mechanisms that did not exist before launching Persistent.

The next challenge is to turn those mechanisms into an actual reduction in decoder wall time.

And I would increasingly judge the value of further Persistent expenditure by its ability to do precisely that.
