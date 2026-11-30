---
title: "A leaner expander for bzip2's first run-length step"
image: assets/social/blog-2026-11-30-leaner-run-length-expander.png
description: "Spotting runs with half the vector loads and writing them without library calls nearly halves bzip2's run-length stage, decoding ordinary text about 7% faster."
---

<div class="post-hero" markdown>

<div class="post-hero-text" markdown>

[mibz2 · Research blog](index.md)
{: .post-kicker }

# A leaner expander for bzip2's first run-length step

Spotting runs with half the vector loads and writing them without library calls nearly halves bzip2's run-length stage, decoding ordinary text about 7% faster.
{: .post-dek }

30 November 2026 · 9 min read · [Research result](#5-what-ships-and-what-comes-next)
{: .post-meta }

</div>

<div class="post-hero-art"><img src="../assets/images/hero.svg" alt=""></div>

</div>

The last thing a bzip2 decoder does to a block, before checking it, is undo the very first
thing the compressor did to it. Before any of bzip2's clever transforms, the compressor
shortens every run of four or more identical bytes: it writes the first four bytes, then one
byte that counts how many more copies followed, from 0 to 255. The format calls this the first
run-length encoding, RLE1. Undoing it means reading the block's bytes, spotting every place
where four equal bytes sit in a row, and replacing each such place, with its count byte, by
the full run.

mibz2 0.5.22 ships a new kernel for that step. It finds the runs with two vector loads for
every 32 byte positions where the old kernel used four, and it writes its output with plain
32-byte vector stores instead of calling the library's copy and fill routines. Measured on
its own, the stage takes 45% less time. On a whole decode of ordinary text with one
thread, mibz2 is about 7% faster, and the gain replicated on three different processors,
including our physical Intel i9 workstation. On the
[Wikidata sample](2026-11-28-when-the-virtual-machine-lies.md){ .il-ref } that most of our
benchmarks use, where the step is about 1% of the work, no change was detected.

Earlier versions of the kernel kept looking 2% to 3% slower on one benchmark of random bytes.
Section 4 shows that the slowdown came from where the compiler placed the rest of the
program's code, not from the kernel, using an experiment that holds the code's placement
fixed. Section 1 works the run-finding trick on eight bytes, section 2 scales it to the real
kernel, section 3 gives the measurements, and section 5 says what ships.

**Takeaways**

- **Half the loads, and no library calls.** Comparing each byte with the next one, once, and
  combining the comparison bits in an ordinary register finds every run of four; plain
  fixed-width vector stores replace the library's copy and fill routines.
- **The stage cost fell by 45%,** from 0.19 to 0.11 processor cycles per byte on Wikidata.
- **Ordinary text decodes 6.6% to 7.4% faster with one thread** on two AMD cloud processors and
  our Intel i9, each beyond noise. Wikidata showed no change, as its small RLE1 share predicts.
- **A same-binary switch cleared the kernel of a phantom loss.** The old kernel, recompiled
  next to the new one, itself ran 3% slower on random bytes: code placement, not the change.

## 1. How do you find four equal bytes without looking at four bytes?

Take an encoded fragment of eight bytes, `b a a a a 2 c d`. It means one `b`, then a run of
`a`: four written out and a count byte of 2, so six `a`s in all, then `c` and `d`. The decoder
must find where the run starts (position 1) and expand it to `baaaaaacd`.

The direct test asks, at each position $k$, whether bytes $k$, $k+1$, $k+2$ and $k+3$ are all
equal. A vector kernel does this for 32 positions at once by loading the bytes four times,
each load shifted by one position, and comparing the first load with each of the other three.
That is four loads and three comparisons for every 32 positions, and it is what mibz2's old
kernel did.

The new kernel asks a smaller question: is byte $k$ equal to byte $k+1$? Call the answer
$e_k$. Four bytes in a row are equal exactly when three neighbouring pairs are, so a run starts
at $k$ when

$$t_k = e_k \wedge e_{k+1} \wedge e_{k+2}.$$

<figure class="bf-fig">
<p class="bf-title">Finding the run in b a a a a 2 c d from one comparison of neighbours</p>
<svg viewBox="0 0 720 250" role="img" aria-label="Eight bytes b a a a a 2 c d. Below them the neighbour test e, which is 1 at positions 1, 2 and 3 where a equals the next a. The same bits shifted by one and by two are ANDed with it; only position 1 has all three set, so the run starts there."><text x="20" y="40" class="bf-ts bf-t-strong">bytes</text><g><rect x="120" y="20" width="60" height="32" rx="4" class="bf-card"/><text x="150" y="42" text-anchor="middle" class="bf-t">b</text><rect x="190" y="20" width="60" height="32" rx="4" class="bf-card-hi"/><text x="220" y="42" text-anchor="middle" class="bf-t">a</text><rect x="260" y="20" width="60" height="32" rx="4" class="bf-card-hi"/><text x="290" y="42" text-anchor="middle" class="bf-t">a</text><rect x="330" y="20" width="60" height="32" rx="4" class="bf-card-hi"/><text x="360" y="42" text-anchor="middle" class="bf-t">a</text><rect x="400" y="20" width="60" height="32" rx="4" class="bf-card-hi"/><text x="430" y="42" text-anchor="middle" class="bf-t">a</text><rect x="470" y="20" width="60" height="32" rx="4" class="bf-slot"/><text x="500" y="42" text-anchor="middle" class="bf-t">2</text><rect x="540" y="20" width="60" height="32" rx="4" class="bf-card"/><text x="570" y="42" text-anchor="middle" class="bf-t">c</text><rect x="610" y="20" width="60" height="32" rx="4" class="bf-card"/><text x="640" y="42" text-anchor="middle" class="bf-t">d</text></g><text x="20" y="92" class="bf-ts">e (byte = next)</text><g class="bf-t"><text x="150" y="92" text-anchor="middle">0</text><text x="220" y="92" text-anchor="middle">1</text><text x="290" y="92" text-anchor="middle">1</text><text x="360" y="92" text-anchor="middle">1</text><text x="430" y="92" text-anchor="middle">0</text><text x="500" y="92" text-anchor="middle">0</text><text x="570" y="92" text-anchor="middle">0</text><text x="640" y="92" text-anchor="middle">–</text></g><text x="20" y="127" class="bf-ts">e shifted by 1</text><g class="bf-tm"><text x="150" y="127" text-anchor="middle">1</text><text x="220" y="127" text-anchor="middle">1</text><text x="290" y="127" text-anchor="middle">1</text><text x="360" y="127" text-anchor="middle">0</text><text x="430" y="127" text-anchor="middle">0</text><text x="500" y="127" text-anchor="middle">0</text><text x="570" y="127" text-anchor="middle">–</text></g><text x="20" y="162" class="bf-ts">e shifted by 2</text><g class="bf-tm"><text x="150" y="162" text-anchor="middle">1</text><text x="220" y="162" text-anchor="middle">1</text><text x="290" y="162" text-anchor="middle">0</text><text x="360" y="162" text-anchor="middle">0</text><text x="430" y="162" text-anchor="middle">0</text><text x="500" y="162" text-anchor="middle">–</text></g><line x1="120" y1="178" x2="670" y2="178" class="bf-rule"/><text x="20" y="205" class="bf-ts bf-t-strong">t = AND of all three</text><rect x="196" y="186" width="48" height="28" rx="4" class="bf-cell-hi"/><g class="bf-t"><text x="150" y="205" text-anchor="middle">0</text><text x="220" y="205" text-anchor="middle" class="bf-t-strong">1</text><text x="290" y="205" text-anchor="middle">0</text><text x="360" y="205" text-anchor="middle">0</text><text x="430" y="205" text-anchor="middle">0</text><text x="500" y="205" text-anchor="middle">0</text></g><text x="20" y="240" class="bf-ttiny">The vector unit computes only the row e (one comparison). The two shifts and the ANDs are three instructions on a 64-bit integer.</text></svg>
<figcaption>Conceptual, worked by hand. Position 1 is the only place where three neighbouring
pairs are equal, so the run of a starts there; its count byte, 2, is four places later.</figcaption>
</figure>

The comparison of neighbours needs only two loads: the bytes from $k$ and the bytes from
$k+1$. The vector unit then packs its 32 answers into the 32 bits of an ordinary integer, one
bit per position, and shifting that integer right by one and by two lines $e_{k+1}$ and
$e_{k+2}$ up under $e_k$. Two shifts and two ANDs on a general register replace two vector
loads and two vector comparisons.

## 2. What changes at full size?

The real kernel takes two such 32-position comparisons side by side, so one 64-bit integer
holds 64 neighbour bits. The last two positions have no $e_{k+1}$ or $e_{k+2}$ inside the
window, so each pass decides 62 positions and the next pass starts 62 bytes further on. Per
pass that is four loads for 62 positions, against the old kernel's four for 32.

Most passes over ordinary data find no run. When the 64-bit result is zero, the kernel writes
the 62 input bytes straight to the output as two 32-byte stores from the registers it already
loaded, and moves on. When it is not zero, it takes the runs in order, lowest bit first: it
copies the literal bytes before the run with one or two 32-byte stores, reads the run's byte
and its count, and fills between 4 and 259 output bytes with 32-byte stores of that byte.

Writing a fixed 32 or 64 bytes when fewer are needed is safe only if the output has room past
its end. The kernel keeps at least 384 spare bytes reserved ahead of its writes, so a store that
overshoots lands in reserved memory that the next write overwrites. This is the same idea as
the [fixed-width writes](2026-11-21-sixteen-at-a-stroke.md){ .il-ref } that sped up the
scanner's symbol output: when the length of a short copy depends on the data, write a fixed
width and advance by the true length, so the processor never has to guess a branch. That post
named this step as a place the idea might apply; this kernel applies it.

The old kernel handed each literal stretch and each run to the standard library's copy and
fill routines. Those routines are fast for long copies, but each call costs a function call,
a length dispatch, and an instruction that resets the upper halves of the vector
registers. The new kernel makes none of these calls inside its loop.

<aside class="il-gloss" markdown>

**Safety.** The kernel still uses unchecked pointer writes, as its predecessor did, and each
one carries a written argument for why it stays inside the reserved buffer. The change removes
more unchecked code than it adds, since the old kernel and an unused second variant were
deleted. Its tests run under Miri, Rust's interpreter for detecting undefined behaviour, and
8,400 randomly generated valid streams decode to the same bytes as libbzip2, the reference
implementation.

</aside>

Which of the two changes, the cheaper test or the direct stores, accounts for how much of the
gain was not measured inside this kernel. One related measurement points to the stores: the
same two-load test, put on its own into a separate pass that only lists the runs, made that
pass no faster.

## 3. How much faster is it, and where?

On Wikidata with one processor, our per-stage profile puts RLE1 at 0.19 processor cycles per
byte before the change and 0.11 after: 45.1% less, with a 95% interval of 44.7% to
45.5%. On Wikidata the stage is about 1% of a decode, so the whole decode could gain at most
about half a percent, too little for a benchmark to see.

Ordinary text is where the gain is visible. The figure below gives the ratio of the new decode
time to the old, for one thread on our text benchmark (the text files of mibz2's own repository at a fixed commit, code and prose, repeated), from three independent runs.
A ratio below 1 is faster, and the bars are 95% intervals over the run's paired rounds. Each
run compares builds that differ in this kernel alone.

<figure class="bf-fig">
<p class="bf-title">Ordinary text, one thread: new decode time over old</p>
<svg viewBox="0 0 720 230" role="img" aria-label="Three interval bars, all left of the line at 1. AMD EPYC 9V74 cloud runner 0.934, interval 0.927 to 0.941. AMD EPYC 7763 cloud runner 0.926, interval 0.915 to 0.939. Intel i9-10900K workstation 0.932, interval 0.927 to 0.937."><line x1="640" y1="20" x2="640" y2="180" class="bf-cut"/><text x="640" y="200" text-anchor="middle" class="bf-tm">1.00</text><text x="440" y="200" text-anchor="middle" class="bf-tm">0.95</text><text x="240" y="200" text-anchor="middle" class="bf-tm">0.90</text><line x1="440" y1="20" x2="440" y2="180" class="bf-rule"/><line x1="240" y1="20" x2="240" y2="180" class="bf-rule"/><text x="20" y="55" class="bf-ts">AMD EPYC 9V74 (CI)</text><line x1="348" y1="50" x2="404" y2="50" class="bf-arrow"/><circle cx="376" cy="50" r="6" class="bf-pill-ready"/><text x="20" y="105" class="bf-ts">AMD EPYC 7763 (CI)</text><line x1="300" y1="100" x2="396" y2="100" class="bf-arrow"/><circle cx="344" cy="100" r="6" class="bf-pill-ready"/><text x="20" y="155" class="bf-ts">Intel i9-10900K</text><line x1="348" y1="150" x2="388" y2="150" class="bf-arrow"/><circle cx="368" cy="150" r="6" class="bf-pill-ready"/><text x="380" y="222" text-anchor="middle" class="bf-ttiny">decode time, new ÷ old (lower is faster)</text></svg>
<figcaption>Measured. The two cloud runs used four virtual processors; the i9 run is the
release gate on our physical workstation, twelve paired rounds. Intervals describe spread
within each run.</figcaption>
</figure>

The gain also shows on the two benchmark files made mostly of runs, one of long runs of
varied bytes and one of a single byte repeated. On the first cloud processor they decode 5.7%
to 6.9% and 8.3% to 10.2% faster at one, two and four threads. With more threads the text
gain fades into noise: at two and four threads its intervals include zero, and on the i9 the
cells from 2 to 20 threads show no change detected either way. Each worker expands its own
block's runs, so at higher thread counts the step runs in parallel and stops being on the
critical path.

No file decoded more slowly beyond noise in any of these runs. Peak memory grew by at most
4.4%, on one small benchmark file at two threads, because the reserved headroom is unchanged
and the output is the same size.

## 4. Why did earlier versions look slower on random bytes?

Earlier versions of this kernel were measured as 2% to 3% slower on a file of
random bytes, a file in which RLE1 is under 1% of the work and nearly no runs
exist. A kernel that finds no runs faster should not make that file slower, so the suspicion
was code layout. Changing one function's size moves every function compiled after it, and the
processor fetches and caches instructions in 64-byte lines, so a function that used to start
at the top of a line may now straddle two. We checked: after the change, none of the 327
functions in mibz2's decoder that could be compared kept its position within a 64-byte line.

To separate the kernel from its placement, we built one program containing both kernels, with
a switch read at run time choosing between them. Both kernels then share every other byte of
the program's code. Running the old kernel inside the new program, against the old program,
measures placement alone; running the new kernel against the old kernel, in the same program,
measures the kernel alone.

The placement arm was slower beyond noise on random bytes at two threads, by 3.0% (0.6% to
5.4%), and by 7.5% on a patterned file, though its kernel was exactly the old one. The kernel
arm was slower beyond noise nowhere: on random bytes its ratios were 0.997, 0.986 and 0.993 at
one, two and four threads, and on text at one thread it was 5.9% faster. The losses that had
held the kernel back were the size of losses that code placement causes on its own.

This changes how we read small losses on files where the changed code barely runs. A 2% to 3%
difference there is within what moving code produces, so a same-binary comparison, where only
the kernel differs, is now how we check a suspicious one.

## 5. What ships and what comes next

The two-load kernel is the default on processors with AVX2 in
[mibz2 0.5.22](https://github.com/lmmx/mibz2/releases/tag/v0.5.22), with no switch; the old
kernel is gone. Processors without AVX2 use the unchanged scalar loop.

The chain is short. A run of four equal bytes is three equal neighbouring pairs, so testing
neighbours needs half the loads and a few integer instructions. Writing fixed-width stores
into reserved room removes the library calls from the loop. Together they nearly halve the
stage, which is enough to make single-threaded text decoding about 7% faster on every
processor we measured.

The test of neighbours applies wherever a decoder looks for a repeated pattern of fixed
length, but the related measurement in section 2 is a caution: on its own, in a pass that did
nothing but list runs, it gained nothing measurable. What remains open is how the gain divides
between the test and the stores inside this kernel, which a same-binary switch of the kind in
section 4 could settle.

---

**Sources:**

- The kernel: [src/rle.rs at the release](https://github.com/lmmx/mibz2/blob/91b7d73f2986c9c6c276e658e5c742c79356a13d/src/rle.rs), shipped in [PR #1703](https://github.com/lmmx/mibz2/pull/1703); its decision rule and benchmark table are in the [lab notebook](https://github.com/lmmx/mibz2/blob/69bc1ec026ee9223ef9439fdd7e6a6ba8a1fd4fd/docs/notebook/2026-11-30-rle1-raw-unrle-adopt-registration.md).
- The same-binary switch experiment: [registration and result](https://github.com/lmmx/mibz2/blob/69bc1ec026ee9223ef9439fdd7e6a6ba8a1fd4fd/docs/notebook/2026-11-30-rle1-unrle-runtime-switch-registration.md); the code-placement census: [lab notebook](https://github.com/lmmx/mibz2/blob/69bc1ec026ee9223ef9439fdd7e6a6ba8a1fd4fd/docs/notebook/2026-11-29-explore-rle1-placebo-layout.md).
- The differential test against libbzip2: [PR #1721](https://github.com/lmmx/mibz2/pull/1721).
- The 0.5.22 release gates (second cloud processor and the i9): [release record](https://github.com/lmmx/mibz2/blob/69bc1ec026ee9223ef9439fdd7e6a6ba8a1fd4fd/frontier/deltas/2026-11-30-release-0-5-22-readback.md).
- Earlier posts: [Sixteen at a stroke](2026-11-21-sixteen-at-a-stroke.md), [When the virtual machine lies](2026-11-28-when-the-virtual-machine-lies.md), [Why mibz2 stops scaling](2026-11-07-why-mibz2-stops-scaling.md).
