# FizzBuzz at the frontier: a second independent reading

Date: 1 December 2026  
Reader: second ChatGPT conversation, at the maintainer's request  
Scope: independent reading of Kiran Gopinathan's article and Buzzsaw's public repository. The earlier conversation's reading, journal and PR were deliberately not consulted. This entry records the initial reading, not the subsequent synthesis of implications for mibz2.

## The result

Gopinathan's [FizzBuzz at the Frontier: With Lean, Humans Need Not Apply](https://kirancodes.me/posts/log-fizzbuzz-frontier.html) describes Buzzsaw, a 1,053-line x86-64 assembly implementation developed by agents over a few weeks. The central achievement is not just high throughput: it is a fast executable with a mechanically checked correctness theorem over a machine model. This changes the conditions under which aggressive optimisation can be undertaken. The specification is stable while implementation choices can be radical, subject to semantic preservation.

The author reports 338 GB/s with buffered pv on a Ryzen 9 9950X and 336 GB/s with a splice reader. The prior reported competition record was 224 GB/s; the more meaningful comparisons are contemporary runs on the same hardware and reader. FizzBuzz is a simple mathematical sequence but a demanding transport and memory-management problem when the objective is to deliver bytes to a pipe.

## How the implementation works

Alex Smith's earlier AVX2 implementation used a single producer and vmsplice; David Frank exploited recurring decimal and divisibility patterns and parallel batch generation with fork-join publication. Buzzsaw retains this structural reuse but pipelines rendering and ordered publication.

A decimal batch has up to 100,000 lines (runtime suffix width S = 3..5, normally 4 or 5). For a full batch of a fixed decimal width and mod-15 phase, most of the suffix digits and Fizz/Buzz text remain unchanged. A reusable slot holds that template. The renderer overwrites the changed decimal prefixes on number lines, using one or two stores of 1, 2, 4 or 8 bytes when appropriate. A new width, phase, or partial batch requires full rendering. The ring size is a multiple of three and of the assignment cycle, ensuring that slots retain compatible phases and thread ownership.

One publisher and independent renderers operate over a ring, with per-slot sequence numbers marking completion and a shared release counter governing reuse. On x86 TSO, observing the completion store implies visibility of earlier slot stores. The publisher submits completed consecutive batches via nonblocking vmsplice, handles partial admissions, EAGAIN and EINTR, and advances the release count. Unlike the earlier fork-join design, renderers need not wait at a global batch barrier.

vmsplice transfers page references into the pipe. The returning system call is not a licence to overwrite the page. Given admitted bytes A, a batch's ending offset e_j and frozen pipe capacity C, A - e_j >= C suffices to conclude that the batch has left the pipe, under the model's premises. Workers can derive ownership from observable state rather than interrogating the reader. Wrapping subtraction is used because the full stream exceeds 2^64 bytes, while the relevant local distance fits. The ring is sized against the granted pipe capacity and the minimum batch size. The design presumes an initially empty pipe, sole writer, no external resizing and a reader which copies bytes rather than splicing page references onward.

Sources: [algorithm specification](https://github.com/kiranandcode/fastest-fizzbuzz/blob/main/docs/np-design.md), [article](https://kirancodes.me/posts/log-fizzbuzz-frontier.html).

## What was proved

The [top-level statement](https://github.com/kiranandcode/fastest-fizzbuzz/blob/main/FizzBuzz/NpMachine/Statement.lean) is:

```lean
def NpShipping_Statement (isa : ISA) (elf : ByteArray) : Prop :=
  Loads elf ∧ Safety isa elf ∧ Completion isa elf
```

- Loads: for passable arguments/environment, a suitable initial state exists; the theorem is not vacuous.
- Safety: every reachable model state preserves the supported domain and the observed byte stream is a correct prefix, even with arbitrary modelled schedules, partial admissions, errors or stalls; specified bad arguments/startup exits produce no output.
- Completion: under fairness, healthy environment and specified resource/syscall premises, valid configurations produce exactly the requested prefix and terminate, or the prescribed error if the ring cannot fit; invalid arguments receive the prescribed exit.

The [composed theorem](https://github.com/kiranandcode/fastest-fizzbuzz/blob/main/FizzBuzz/NpCompose/PubShipOpen.lean) ends with an unconditional (relative to the model) npShipping theorem for NpGlue.KrakenISA and NpElf.bytes, discharging the earlier open publisher obligations. It covers the supported range through 10^19 - 1 lines, up to 64 CPUs, and permitted runtime tunings. This is a family of configurations, not just one tuned benchmark.

The work starts with Kraken instruction semantics, adds concurrent x86 TSO, Linux and reader transition semantics and missing instructions, and ties the proof to exact executable bytes. The [check script](https://github.com/kiranandcode/fastest-fizzbuzz/blob/main/check.sh) audits proof assumptions and the correspondence of the frozen binary and formal representation, including a decoder cross-check and reassembly. Trust is concentrated in the model, loader, instruction semantics/decoder, proof kernel and environmental assumptions; it is not abolished. A proof in this model is not proof of arbitrary Linux behaviour or a theorem of wall-clock optimality. The separate [cost-model task](https://github.com/kiranandcode/fastest-fizzbuzz/blob/main/TASK-np-cost.md) explicitly distinguishes model lower bounds from empirical time.

## Performance: measure the full physical system

Reported peak throughputs (decimal GB/s):

| Machine and reader | Buzzsaw | David Frank |
|---|---:|---:|
| 9950X, buffered pv | 338 | 323 |
| 9950X, splice | 336 | 324 |
| 5950X, buffered pv | 287 | 241 |
| 9950X, plain pv | 194 | 192 |

These are peaks of reported sweeps, not an assertion of paired gains at all thread counts. The article's same-reader comparison shows that plain pv becomes the limiting station; at 9+ cores Buzzsaw holds around 160–180 GB/s where David's design falls to around 90. The splice-reader benchmark lies outside the copying-reader premise of the theorem; the article also explicitly says its 1–3-core figures use a variant with workers taking turns publishing. Do not attribute every performance plot to one verified binary without an exact artifact pin. The frozen record below supplies a separate exact-artifact comparison. No benchmark or proof was independently rerun for this reading.

## How the research was organised

The public development records are revealing. Unlike mibz2, the project uses a lead-directed division of labour, isolated worktrees and explicit specialist lanes. Proof work decomposes into the mathematical specification, machine semantics, decoded bytes, instruction/routine proofs, composition and cost. The remaining obligations can be represented as propositions rather than vaguely stated tasks. This allows independently developed results to accumulate towards a machine-checkable endpoint.

Exploratory performance work was deliberately simplified on 17 November: raw measurements and concise experimental observations rather than heavy registration and checkpoint packages; rigorous candidate comparison once a promising implementation justified it, without relaxing proof soundness. This is a distinction between the cost of an exploratory observation and the cost of a shipping assertion.

The [18 November handover](https://github.com/kiranandcode/fastest-fizzbuzz/blob/main/HANDOVER.md) is instructively candid about failed designs and unfinished verification. It insists that the same exact ELF must carry the performance and correctness results. The [freeze record](https://github.com/kiranandcode/fastest-fizzbuzz/blob/main/experiments/np-asm/FROZEN.md) pins SHA-256 f5526fd2b0f8f68f8dd53a7f2116b85fa27438a71a7387a5a556a2ab0562f0d6. It records 320 successful runs of the comparison matrix, 181.3 GB/s versus David's best contemporary 156.8 on the development machine at 12 producer threads, and explicitly retains an overlapping-range exception in splice16 at k=12. After selection, speed variants stop; correctness fixes require a new pin and comparison. Runtime tuning within the proved range does not change executable bytes.

Resource arbitration is mechanical: proving and benchmark activity do not contend on the same host, benchmarks are broken into bounded chunks, memory limits and separate worktree caches keep the proof workers productive. The [phase history](https://github.com/kiranandcode/fastest-fizzbuzz/blob/main/PHASES.md), [agent instructions](https://github.com/kiranandcode/fastest-fizzbuzz/blob/main/AGENTS.md) and [cost task](https://github.com/kiranandcode/fastest-fizzbuzz/blob/main/TASK-np-cost.md) show that the eventual theorem followed many failed intermediate approaches.

## General lessons from the first reading

1. Correctness can enable exploration: formal semantic checks can permit transformations that would otherwise be prohibitively difficult for humans to review.
2. Stable specifications are reusable intellectual assets; their implementations may change.
3. Epistemic expenditure should match the maturity of a decision. Exploratory observations and shipping evidence need not cost the same.
4. Convergence requires stopping exploration long enough for a chosen artifact to become an accepted result.
5. Machine-checkable obligations make a precise shared research frontier.
6. Optimisation is about the full physical computation, not just a local arithmetic kernel: representation, memory traffic, transport, ownership and coordination matter.
7. Verification infrastructure is itself an architectural investment; proof generators, composition lemmas and appropriate abstractions can make later verification economical.

A cursory comparison only: Buzzsaw has a fixed functional output and a lead-directed research process, while mibz2 has a decentralised frontier, multiple decoder regimes, and an evolving empirical system model. Both involve memory locality, resource constraints, concurrency and bottleneck migration. It would be premature to import one organisation into the other.

The article's claim about the end of systems engineering is stronger than the evidence supports. Human research direction, earlier human inventions, carefully chosen abstractions and trusted semantics remain crucial. What appears to change is how often human expertise must be exercised directly, and how much agent-produced reasoning can be accumulated and mechanically checked.

## Scope

Independent reading, not an original proof or benchmark reproduction. Public Buzzsaw sources were consulted; the previous chatbot's journal/PR were not. No proposed mibz2 policy change or research claim is part of this entry.
