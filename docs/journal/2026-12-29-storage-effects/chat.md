I think the right place to start is with a particular failure in mibz2, and ask **what is the smallest amount of information that would have made that implementation impossible to generate?**

I've worked through this against the historical Rust source, including the review that caught the failure. I've also built a small executable experiment, because I wanted to see how far the idea survives contact with an actual implementation.

- [tour_plan.py](sandbox:/workspace/scratch/6192da5f7b33/tour_plan.py) — the organisational description, checker, Rust generator and performance interpretation.
- [tour_variants.rs](sandbox:/workspace/scratch/6192da5f7b33/tour_variants.rs) — the three generated Rust implementations, with tests.

The Python model passed 12,960 comparisons. I also recreated the first historical BWT regression input. The generated Rust hasn't been compiled because this environment lacks `rustc`. The generator will compile and run its Rust tests when one is available.

This is an isolated research demonstration, with no changes to either repository.

# 1. Start with the failure

The example I've chosen is the **out-tail paged tour**, introduced into mibz2 in 0.5.25.

The relevant sources are:

- [The production Rust implementation](https://github.com/lmmx/mibz2/blob/v0.5.25/src/open/out_tail_tour.rs)
- [The production port and review findings](https://github.com/lmmx/mibz2/blob/908b157b/research/composition-probes/osf-production-port/README.md)
- [Your article explaining the optimisation](https://github.com/lmmx/mibz2/blob/master/docs/site/blog/2026-12-22-unwritten-output-as-scratch-space.md)

This is an unusually good example because it contains a successful optimisation, a failed implementation, a mathematically interesting counterexample and a genuine resource trade-off.

## The computation

The decoder has a table of links. It traverses the links and records the resulting sequence of word codes into pages borrowed from the unwritten output buffer.

It subsequently spells those codes into bytes, working from the beginning of the buffer.

Eventually the growing output threatens to overwrite the unread codes.

At this point, the decoder makes a very clever observation.

**The link table is no longer needed by the tour. We can put the remaining codes there.**

This avoids allocating another large working buffer.

```mermaid
flowchart TD
    A["Link table"] --> B["Traverse permutation"]
    B --> C["Codes in output tail"]
    C --> D["Spell output forwards"]
    D --> E{"Approaching unread codes?"}
    E -->|No| D
    E -->|Yes| F["Move remaining codes into link table"]
    F --> G["Finish spelling"]
```

The historical implementation had a defect.

Although the tour no longer needed the link table, **the fallback implementation still needed it**.

There are valid bzip2 inputs for which the marked cycle spells fewer than the required number of bytes. The experimental implementation could discover this after evacuating the codes, return `false`, and invoke the original walk.

The original walk would then consume a corrupted link table.

The released repair was to make spelling finish the job itself, repeating the marked cycle to the required length, as the reference decoder does.

This is the precise distinction I'd like our algebra to capture.

# 2. What information was missing?

Consider the different ways we might describe the computation.

| Existing description | What it knows | What it loses |
|---|---|---|
| Mathematical BWT specification | Required output, permutation, marked row | Physical storage and fallback implementation |
| Rust types | Mutable slices, element widths, ownership | Whether the `u32` values still represent links |
| Memory-access distillate | Addresses, sizes, loads, stores, address dependencies | Which future computation requires the original contents |
| Stage cost model | Construction, tour and spelling costs | Cross-stage obligations concerning individual values |
| Successful benchmark | Time and correctness on exercised inputs | The unexercised fallback path |

The [existing `dstl 1` format](https://github.com/lmmx/mibz2/blob/master/research/projectors/FORMAT.md) is particularly instructive. It records address dependence, but deliberately doesn't record the semantic identity of stored values.

A trace showing that we wrote to the link table is sufficient for a cache simulation.

It is insufficient to determine whether we were entitled to destroy the links.

Equally, Rust's borrow checker can establish that the mutable access is permissible while having no idea that the decoder might subsequently require the original permutation.

There's a missing distinction between **the lifetime of an allocation and the lifetime of information held in that allocation**.

That seems to me to be the first indispensable primitive.

# 3. A minimal typed algebra

Let's avoid introducing general-purpose loops, expressions, type inference, machine descriptions, scheduling languages and so on.

For this example, I think we need three things:

1. Storage regions.
2. Logical values inhabiting those regions.
3. Operations with requirements and effects.

## 3.1 Regions

Our little universe of storage is:

\[
\mathcal R =
\{\mathrm{Pages},\mathrm{Edges},\mathrm{Scratch}\}
\]

With physical representations:

| Region | Element type | Width |
|---|---|---:|
| Pages | `u16` | 2 bytes |
| Edges | `u32` | 4 bytes |
| Scratch | `u16` | 2 bytes |

In the executable prototype, this is simply:

```python
@dataclass(frozen=True)
class Region:
    name: str
    width: int

SOURCE  = Region("codes", 2)
EDGES   = Region("edges", 4)
PRIVATE = Region("scratch", 2)
```

Nothing especially sophisticated yet.

## 3.2 Logical values

The important additional type is the meaning of the contents.

```python
@dataclass(frozen=True)
class Value:
    region: Region
    version: str
```

We can now distinguish:

```python
Value(EDGES, "links")
Value(EDGES, "evacuated")
```

These have identical physical locations, identical element representations, identical allocation costs and quite different meanings.

Let's introduce a typing context \(\Gamma\) describing the current contents of our allocations.

Initially:

\[
\Gamma_0 =
\begin{cases}
\mathrm{Pages} \mapsto \mathrm{UnreadCodes}\\
\mathrm{Edges} \mapsto \mathrm{Links}\\
\mathrm{Scratch} \mapsto \mathrm{Free}
\end{cases}
\]

After evacuating into the link table:

\[
\Gamma_1 =
\begin{cases}
\mathrm{Pages} \mapsto \mathrm{Consumed}\\
\mathrm{Edges} \mapsto \mathrm{EvacuatedCodes}\\
\mathrm{Scratch} \mapsto \mathrm{Free}
\end{cases}
\]

The context is a description of **what information is available to subsequent computations**.

The prototype conservatively invalidates the entire links capability when any of its storage is overwritten. It doesn't yet attempt to prove that individual surviving entries might be sufficient.

## 3.3 Operations

We need just these operations for the experiment:

```text
Move(source, destination)
Spell(source)
Finish(short_cycle_policy)
```

With two possible finishing policies:

```text
Repeat
Retry
```

Mathematically, an operation is a partial transformation of the typing context.

\[
a:\Gamma\rightharpoonup\Gamma'
\]

Partial because an operation may require information that is no longer present.

Composition is correspondingly simple.

\[
\frac{
a:\Gamma_0\rightarrow\Gamma_1
\qquad
b:\Gamma_1\rightarrow\Gamma_2
}{
a;b:\Gamma_0\rightarrow\Gamma_2
}
\]

This is the entire compositional mechanism we need for the first experiment.

It resembles a small typestate or effect system. There is no need to invent a new mathematical foundation for this part.

# 4. The common organisational description

Now we can write the actual description once.

From the prototype:

```python
def plan(place: Region, short: Exit) -> Plan:
    saved = Value(place, "evacuated")

    return (
        Move(INPUT, saved),
        Spell(saved),
        Finish(short),
    )
```

The author supplies only two decisions.

- Where should the evacuated codes reside?
- What should happen if the cycle is short?

The relationship between the producer and consumer is expressed once, through `saved`.

There is no separate description telling the performance interface where the spelling stage obtains its codes. It follows from the same value.

Here are the four possible programmes.

| Evacuation destination | Short-cycle policy | Verdict |
|---|---|---|
| Private scratch | Repeat | Accepted |
| Private scratch | Retry | Accepted |
| Link table | Repeat | Accepted |
| Link table | Retry | **Rejected** |

The third represents the essential storage and finishing decisions of the successful production implementation.

The fourth represents the historical failure.

The first two are alternative designs generated by changing the organisational decisions.

## Why the fourth fails mechanically

`Retry` has a requirement:

\[
\Gamma(\mathrm{Edges})=\mathrm{Links}
\]

But moving the codes into the link table establishes:

\[
\Gamma(\mathrm{Edges})=\mathrm{EvacuatedCodes}
\]

Therefore the composition is ill-typed.

```mermaid
flowchart TD
    A["Edges contain links"] --> B["Evacuate codes into edges"]
    B --> C["Edges contain codes"]
    C --> D["Spell remaining codes"]
    D --> E{"Short cycle?"}
    E -->|No| F["Complete"]
    E -->|Yes| G["Repeat existing output"]
    E -->|Yes| H["Retry original walk"]
    H --> I["Rejected — links unavailable"]
```

The actual output of my checker was:

```text
via_edges_retry REJECT
Region(name='edges', width=4):
need links, found evacuated
```

This is worth dwelling on.

The checker does not know about bzip2. It doesn't know what interval exchange is. It doesn't know the historical review finding.

It knows that one operation destroys a value required by another.

And it rejects the programme before generating Rust.

## But is the failing branch actually reachable?

This is where we need the domain mathematics.

It would be legitimate to object that if the short-cycle branch were unreachable, the rejection might be unnecessarily conservative.

So I reproduced the construction from [`off_cycle_thick_strip_is_exact`](https://github.com/lmmx/mibz2/blob/v0.5.25/src/open/spirals.rs), using the original random generator seed, vocabulary construction, cyclic BWT and insertion of the additional fixed rows.

The result of executing the model was:

| Observation | Reproduced value |
|---|---:|
| Original text length | 200,000 |
| Additional fixed rows | 1,000 |
| BWT column length | 201,000 |
| Marked cycle length | 200,000 |
| Required repeated output | 1,000 |

The fallback condition is therefore real.

Both finishing variants in the model produced the reference output, using a simplified handoff with byte-sized dictionary words.

I haven't reimplemented the entire Open induction or run the historical Rust binary. This establishes the mathematical witness and tests the isolated organisational decision. The production review establishes that the historical implementation actually encountered the defect.

That's quite a nice division of labour.

- The domain mathematics establishes reachability.
- The organisational algebra establishes incompatibility.
- The implementation checks establish correspondence with the actual code.

# 5. Deriving alternative Rust implementations

Now we come to the Exo-like part.

Once the plan is accepted, we lower it to two loop bodies.

The first evacuates the codes.

The second consumes the evacuated codes.

For the private-scratch version, the generated Rust contains:

```rust
for i in 0..codes.len() {
    let code = codes[i];
    scratch[i] = code as u16;
}
```

Followed by:

```rust
for i in 0..codes.len() {
    if d == out.len() {
        break;
    }

    let code = scratch[i];
    let word = words[code as usize];

    let len = word.len().min(out.len() - d);
    out[d..d + len].copy_from_slice(&word[..len]);
    d += len;
}
```

For the borrowed-links version, the source becomes:

```rust
for i in 0..codes.len() {
    let code = codes[i];
    edges[i] = code as u32;
}
```

The corresponding spelling loop now obtains its code from:

```rust
let code = edges[i];
```

The `Repeat` finishing operation generates:

```rust
for i in d..out.len() {
    out[i] = out[i - d];
}
```

The `Retry` operation generates:

```rust
if d < out.len() {
    return false;
}
```

The rejected combination never reaches the generator.

I've omitted the instrumentation and assertions here for readability. They're present in the generated file.

This is intentionally a reduced version of the real kernel. The production implementation additionally handles the ordered traversal of scattered pages, fixed-width inline copies, long words and the actual dictionary representation.

Those decisions are unchanged by the transformation I've isolated.

That matters because there's no benefit in forcing ourselves to re-express all of them simply to study the evacuation decision.

# 6. Deriving the performance interface

This is where Weft's contribution becomes particularly relevant.

The same organisational plan lowers into the following abstract access sites:

\[
\begin{aligned}
\mathrm{Move}(A,B)&\Rightarrow
[\mathrm{Read}(A),\mathrm{Write}(B)]\\
\mathrm{Spell}(B)&\Rightarrow
[\mathrm{Read}(B)]
\end{aligned}
\]

In the prototype, each access site knows its region and physical element width.

It has two interpretations.

```python
site.rust()
site.event(i)
```

One produces the actual Rust memory operation and optional logging instruction.

The other produces the corresponding region, offset, access size and direction for the performance model.

For example, the link-table store:

```rust
edges[i] = code as u32;
```

has the corresponding event:

```text
Write(edges, offset = 4i, size = 4)
```

For private scratch:

```text
Write(scratch, offset = 2i, size = 2)
```

Both originate from the same access-site description.

The generator doesn't need an independent account of which variant uses which element width.

## Now derive the resource equations

Let:

- \(m\) be the number of codes evacuated.
- \(k\leq m\) be the number subsequently consumed.
- \(w\) be the destination element width.

The evacuation operation contributes:

\[
2m+wm
\]

bytes of logical memory accesses.

The consumption operation contributes:

\[
wk
\]

Therefore:

\[
\boxed{
B_{\mathrm{access}}=2m+w(m+k)
}
\]

This formula follows directly from the two loop bodies.

For a full page of 256 codes, all consumed:

| Resource | Private `u16` | Borrowed `u32` |
|---|---:|---:|
| Read original codes | 512 B | 512 B |
| Write evacuated codes | 512 B | 1,024 B |
| Read evacuated codes | 512 B | 1,024 B |
| **Total logical accesses** | **1,536 B** | **2,560 B** |
| Additional destination capacity required | 512 B | 0 B |
| Original links preserved | Yes | No |

These values were also obtained by executing the performance interpretation.

There is something quite revealing here.

**The borrowed implementation performs 66.7% more logical memory traffic in this isolated operation.**

And it requires no additional destination allocation.

Which is faster?

The algebra cannot yet tell us.

That is exactly the right outcome.

## The distinction between access volume and physical traffic

Your historical [borrowed-versus-private scratch comparison](https://github.com/lmmx/mibz2/blob/908b157b/research/composition-probes/pshl-flat-tour-i9/README.md) found that the broader borrowed implementation used less measured DRAM traffic than the five private-storage alternatives.

The comparison covered several combined techniques, so it doesn't isolate the small choice in my generator. Nevertheless, it illustrates why a simplistic byte-count model would be dangerous.

The borrowed implementation can reuse storage that is already resident.

The private allocation may introduce additional cache lines, first touches and competition with neighbouring workers.

We now have a natural division of responsibility.

| Quantity | How obtained |
|---|---|
| Logical accesses | Derived from the plan |
| Element widths | Derived from representation |
| Incremental storage | Derived from allocation choice and liveness |
| Whether fallback remains possible | Derived from the typing context |
| Cache-line addresses | Derived once physical placement is supplied |
| Cache misses | Projected under a cache model |
| Additional shared-cache interference | Estimated under worker/host conditions |
| Exposed latency | Calibrated against execution |
| Actual throughput | Measured |

This is the connection to your CFAR work.

The common organisational description supplies the performance interface with facts that would otherwise need to be reconstructed from generated code or supplied manually by an agent.

# 7. Which information should actually be stored?

This is where I would be quite ruthless about minimality.

There is a temptation to introduce a large record which describes everything about an intermediate value.

But much of that information can be derived.

| Information | Supplied or derived? |
|---|---|
| Logical meaning of a value | Supplied |
| Physical encoding | Selected |
| Operation consuming a value | Supplied through the programme |
| Physical region chosen | Selected |
| Last consumer | Derived from uses, including alternative exits |
| Lifetime | Derived from production and last use |
| Number of consumers | Derived, possibly input-dependent |
| Required storage capacity | Derived from extent and representation |
| Permission to overwrite | Derived from live obligations |
| Access widths | Derived from lowering |
| Exact runtime reuse | Observed or derived from input |
| Hardware contention | Modelled or measured |

This leads me to a slightly different formulation of the Weft idea.

**The primitive information is the structure of observations. Lifetimes, sharing, materialisation opportunities and several cost quantities are consequences of that structure.**

For instance, if we know the consumers of a value \(v\), its last use in a sequential schedule \(\sigma\) is:

\[
\operatorname{lastUse}(v,\sigma)
=
\max_{c\in\operatorname{consumers}(v)}
\sigma(c)
\]

But the consumer set must include fallback paths.

That omission explains the historical bug.

For concurrent computations we need a partial order rather than a single maximum. The condition becomes that every relevant consumer has completed before the destructive reuse.

That generalisation becomes important for upigz.

# 8. What should Lean prove?

I would resist encoding this as a general theory of efficient programmes initially.

I'd start with a small reusable theorem about **representation preservation under destructive storage reuse**.

Suppose:

- \(M\) is a physical memory.
- \(\Gamma\) describes the values presently represented by it.
- \(L\) is a set of values required by the continuation.
- \(W\) is a physical write.

If:

\[
\operatorname{footprint}(W)
\cap
\operatorname{storage}(L)
=\varnothing
\]

then applying \(W\) preserves the representation of every value in \(L\), assuming the representation relation depends only on the stated storage.

This is a version of a frame property, familiar from separation logic.

But there is an even more interesting theorem specific to mibz2.

Let \(s\) be the byte sequence associated with the marked cycle. Assuming \(s\) is nonempty, define

\[
\operatorname{finish}(s,n)[i]
=
s[i\bmod |s|].
\]

If the stock walk produces that sequence, then `Finish(Repeat)` requires only the already-spelled cycle.

Consequently, it eliminates the dependency on the original link table.

```mermaid
flowchart TD
    A["Correctness of repeating the marked cycle"] --> B["Finish needs only spelled bytes"]
    B --> C["Fallback no longer requires links"]
    C --> D["Links become available for reuse"]
    D --> E["Evacuation requires no extra allocation"]
```

This is, to me, one of the most exciting consequences of the exercise.

**A mathematical proof can shorten the lifetime of a physical resource.**

The theorem about periodic output changes the consumer requirements. That changes the legal storage schedules. That changes the performance interface.

You can follow the consequences all the way from the mathematics to the machine.

And that really is a reason to integrate the Lean work with the optimisation machinery.

# 9. Does the same construction transfer to upigz?

Let's try the actual existing match-copy kernel in [`upigz/src/fast.rs`](https://github.com/lmmx/upigz/blob/master/src/fast.rs).

Its `Sym` abstraction already supplies two physical representations.

| Representation | Symbols per eight-byte word |
|---|---:|
| `u8` | 8 |
| `u16` | 4 |

For a distance-one match, the implementation writes four words unconditionally.

For a `u16` symbolic decoder, that's 16 symbols.

The logical match might contain just three symbols.

For the current linear output buffer, these surplus stores are permitted by its margin invariant.

Now consider the proposed circular speculative history buffer.

## Expressing the same problem in our algebra

Let \(H_j\) represent an individual history value and \(M_i\) its physical storage slot.

For an initial full window of \(W=32768\) symbols:

\[
\Gamma(M_i)=H_i
\]

After emitting three new symbols, the first three old values can expire.

The remaining historical values must be preserved.

\[
L=\{H_3,H_4,\ldots,H_{32767}\}
\]

But a four-word splat into a circular `u16` buffer writes:

\[
W_{\mathrm{physical}}=[0,16)
\]

The logically expired region is:

\[
W_{\mathrm{available}}=[0,3)
\]

Therefore:

\[
W_{\mathrm{physical}}\setminus
W_{\mathrm{available}}
=[3,16)
\]

Thirteen still-live historical values are overwritten.

The next match at distance 32,768 can observe the first of those values.

This is exactly the same failure of representation preservation as the mibz2 link-table example.

The executable experiment uses the same `require` operation to detect the missing value.

| Candidate | Physical stores | Result on the witness |
|---|---:|---|
| Existing linear layout with sufficient margin | 16 | Accepted |
| Exactly 32,768-symbol ring | 16 | **Rejected** |
| Exactly 32,768-symbol ring with exact copies | 3 | Accepted |
| 32,781-symbol ring with correct indexing | 16 | Accepted |

The final row demonstrates the particular witness only. It doesn't establish that 13 surplus slots suffice for every match-copy path.

## A more general deduction

Something useful falls out of this immediately.

Suppose a particular lowering:

- Retains \(W\) symbols.
- Advances the logical cursor by \(\ell\).
- Writes \(p\geq\ell\) successive physical symbols.

The surplus is:

\[
s=p-\ell
\]

A sufficient capacity condition for preserving the entire required history under straightforward circular addressing, with correctly ordered reads and writes, is:

\[
\boxed{C\geq W+s_{\max}}
\]

For the five-word copy path in upigz, the maximum surplus from rounding a positive length up to a group of five words is:

\[
s_{\max}=5\,PW-1
\]

That yields:

| Representation | PW | Maximum surplus | Sufficient logical ring capacity for this condition |
|---|---:|---:|---:|
| `u8` | 8 | 39 symbols | 32,807 symbols |
| `u16` | 4 | 19 symbols | 32,787 symbols |

This is a capacity condition. It doesn't by itself solve contiguous machine operations crossing the physical boundary, overlapping reads during expansion, or bounds safety.

But notice what has happened.

We started with an invariant needed to make a particular transformation legal, and we've derived a storage requirement for the cost model.

An agent investigating ring-buffer designs should never have to rediscover those numbers.

# 10. There is a second upigz example that the algebra doesn't yet handle

Your [November parallel decoding experiment](https://github.com/lmmx/upigz/blob/master/docs/journal/2026-11-22-kernel-and-parallel.md) discovered a serious performance regression caused by queuing resolution before making the next window available.

The reported time ratios against rapidgzip were:

| Organisation | Relative time |
|---|---:|
| Resolution as a queued task, exposing the serial chain | 1.130 |
| Window handoff separated from resolution | 0.677 |

Both organisations can preserve the correct values.

Both can perform essentially the same logical work.

Our existing version checker will accept both.

And it should.

What differentiates them is the availability of an intermediate result.

The problematic organisation effectively creates:

```mermaid
flowchart TD
    A["Pass 1 of chunk k"] --> B["Resolve chunk k"]
    B --> C["Produce next window"]
    C --> D["Resolve chunk k+1"]
```

Whereas the successful organisation permits:

```mermaid
flowchart TD
    A["Pass 1 of chunk k"] --> B["Produce next window"]
    B --> C["Resolve chunk k"]
    B --> D["Resolve chunk k+1"]
```

Both diagrams suppress the other inputs and the rest of the pipeline.

To distinguish them, we need an additional concept in the algebra:

\[
\operatorname{ready}(v)
\]

The earliest event after which a particular value can be consumed.

We now have two temporal properties of a value.

\[
\boxed{
\operatorname{ready}(v)
\quad\text{and}\quad
\operatorname{lastUse}(v)
}
\]

- Readiness determines when computation can proceed.
- Last use determines when storage can be reclaimed.

These are almost dual properties.

The first exposes opportunities for concurrency; the second exposes opportunities for storage reuse.

This is where I'd extend the language next. There is concrete evidence from your projects that each property buys us something.

# 11. What reasoning does this actually eliminate?

Having constructed the prototype, I think we can now be fairly precise about this.

### Reasoning genuinely eliminated

| Task | How it disappears |
|---|---|
| Rechecking whether fallback still has its inputs | Version checking over every admitted continuation |
| Recalculating storage widths | Derived from physical representation |
| Writing separate trace transformations | Generated from the same locations as Rust operations |
| Recalculating temporary storage | Derived from representation and lifetime |
| Discovering incompatible destructive rewrites | Composition fails its preconditions |
| Rebuilding access-count equations | Interpretation of the access sites |
| Re-implementing known combinations | Parameterisation of checked lowering rules |

### Reasoning that remains

| Task | Why it remains |
|---|---|
| Discovering first-return induction | Requires new algorithmic mathematics |
| Establishing the marked-cycle repetition law | Requires bzip2-specific semantics |
| Establishing overlapping-copy equivalence | Requires LZ77-specific semantics |
| Understanding execution-unit contention | Requires machine knowledge and calibration |
| Predicting LLVM's lowering | Requires compiled-code inspection or a substantially richer model |
| Discovering a novel representation | Remains an open-ended research activity |

### Reasoning that risks merely being relocated

This is the particularly important category.

If writing a new flavour of match copy requires an agent to:

1. Extend the language.
2. Extend the interpreter.
3. Extend the Rust emitter.
4. Extend the proof machinery.
5. Extend the performance projector.
6. Extend the diagnostic tooling.

Then we have probably made its job harder.

The experimental implementation I've produced contains roughly a few hundred lines of Python to generate a relatively modest amount of Rust. It would be premature to claim a productivity gain from that alone.

The value would appear when the *next* implementation is available by supplying a handful of decisions, with no corresponding expansion of the machinery.

That's the experiment I would use to determine whether to continue investing in it.

---

# 12. What I now think the common organisational description should be

Having worked through both cases, I'd actually propose something smaller than the six-part organisation I suggested in our Weft discussion.

My current candidate would be a **typed graph of values, observations and effects**, with an independently selectable physical realisation.

The essential information would be:

| Primitive | Meaning |
|---|---|
| Value | What information exists |
| Definition | How that information is obtained |
| Observation | Which operation requires which version |
| Effect | What an operation changes |
| Representation | How a value is physically encoded |
| Placement | Which storage contains it |
| Order | Which events must precede others |

From those, we should attempt to derive:

- Sharing.
- Preparation scope.
- Readiness.
- Lifetime.
- Legal storage reuse.
- Resource demand.
- Available parallelism.
- Abstract cost changes.

The worker and host state would enter when evaluating a particular realisation against a machine.

There is no requirement that the same mathematical language express all the internal details of a BWT induction and a DEFLATE match. They can remain separate domains with separate proofs.

What they share is the ability to explain to an optimiser **what information they produce, what observations they promise to preserve, and what resources their implementations consume**.

The most compelling outcome for me is that the same missing piece of information explains two quite different problems:

- In mibz2, the optimiser didn't know that a dormant fallback still needed the links.
- In upigz, an optimiser composing a wide copy with a ring might fail to know that a future match still needs the old history.

In both cases the computation could proceed faster by destroying information earlier.

In both cases the question determining whether it may do so is:

**Who can still observe this value?**

That is where I would begin building the common algebra.
