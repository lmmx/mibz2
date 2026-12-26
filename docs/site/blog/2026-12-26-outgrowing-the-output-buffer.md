---
title: "Outgrowing the output buffer without starting again"
image: assets/social/blog-2026-12-26-outgrowing-the-output-buffer.png
description: "A bzip2 file never records how large its contents are, so mibz2 now keeps every finished block when its initial estimate proves insufficient."
releases: ["0.5.36"]
---

<div class="post-hero" markdown>

<div class="post-hero-text" markdown>

[mibz2 · Research blog](index.md)
{: .post-kicker }

# Outgrowing the output buffer without starting again

A bzip2 file never records how large its contents are, so mibz2 now keeps every finished block when its initial estimate proves insufficient.
{: .post-dek }

26 December 2026 · 8 min read · [Research result](#5-what-did-decoding-once-save)
{: .post-meta }

Shipped in mibz2 [0.5.36](../benchmarks/history.md#release-0-5-36) ([changelog](https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0536---2026-12-24))
{: .post-shipped }

</div>

<div class="post-hero-art"><img src="../assets/images/hero.svg" alt=""></div>

</div>

Suppose you ask a library to decompress a file and return everything in one piece of memory. Before it
can write the first byte, it has to reserve somewhere to put the last one, and a bzip2 file does not
say how long its contents are. The library has to guess. This post is about what a fast decoder should
do when the guess turns out to be too small.

Until this month, mibz2 did the simplest safe thing. Its fastest way of returning a whole output would
stop, throw away everything it had decoded, and hand the file to a slower method that began again at the
first byte. The answer was always right. But any output above 1 GiB, and some much smaller ones, were
being decoded nearly twice.

Release 0.5.36 finishes what it has started. On our ten-core workstation, a call that returns 1.68 GB
now takes 268 ms where it took 551. An 839 MB output, which already fitted, takes the same time as
before. [Section 1](#1-why-does-the-decoder-have-to-guess) explains the guess, and
[section 2](#2-what-happened-when-the-guess-was-too-small) what a wrong one cost. The interesting part is
[section 3](#3-how-can-a-buffer-grow-while-ten-threads-write-to-it): how a buffer can be replaced while ten threads are
writing into it. [Section 4](#4-why-not-grow-a-little-at-a-time) describes the version that worked and was
still too slow, and [section 5](#5-what-did-decoding-once-save) has the measurements.

## 1. Why does the decoder have to guess?

bzip2 cuts its input into blocks of up to 900 kB and compresses each one separately, so a decoder can
give the blocks to different threads. To write them straight into one shared result, though, each thread
has to know where its block begins, and that is the total length of all the blocks before it. The format
records none of those lengths.

mibz2 gets round this in two steps, described in [an earlier
post](2026-12-22-when-returning-the-output-becomes-the-bottleneck.md#3-why-copy-the-blocks-at-all). A thread first
takes a block almost to the end, far enough to count exactly how many bytes it will produce, and pauses.
Once every earlier block has been counted too, the block's place is known, and its text is written there
directly. No finished block is ever copied.

That settles where each block goes *within* the result. It does not say how big the result must be, and the
memory has to be reserved before any block has been counted. So the decoder estimates. It finds where the
blocks start in the compressed file, and allows each full-sized one about 1 MiB of output, or less if its
compressed form is very short.

The allowance is generous for ordinary data, because a 900 kB block usually produces about 900 kB. It can still
fall short. Before anything else, bzip2 shortens long repeats of a single byte, replacing up to 255
of them with five bytes. The 900 kB limit applies after that step, so a block full of long repeats can
produce many megabytes.

## 2. What happened when the guess was too small?

The estimate had a ceiling as well: no reservation went above 1 GiB. There were therefore two ways to
run out of room. A large output met the ceiling, and a repetitive one of any size could outgrow its
estimate.

In both cases the decoder reached a block that did not fit and gave up on the whole attempt. The older method then
started from the beginning. It copies its blocks into a buffer that can grow, so it could always finish, at the
price of a full second decode.

<figure class="bf-fig" id="twice">
<p class="bf-title">One call that returns 1.68 GB, before and after</p>
<!-- fig:twice -->
<svg viewBox="0 0 720 198" role="img" aria-label="Two bars of time for one call. 0.5.35: about 177 ms decoding the first GiB, then about 374 ms decoding the whole 1.68 GB again, 551 ms in all. 0.5.36: 268 ms, decoding it once."><text class="bf-ts" x="78.0" y="45.0" text-anchor="end" style="font-size:15px">0.5.35</text><rect x="90.0" y="22.0" width="176.6" height="36.0" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-t" x="178.3" y="45.0" text-anchor="middle" style="font-size:14px">decode 1 GiB</text><rect x="266.6" y="22.0" width="374.2" height="36.0" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-t" x="453.7" y="45.0" text-anchor="middle" style="font-size:14px">decode all 1.68 GB again</text><text class="bf-ts" x="648.8" y="45.0" text-anchor="start" style="font-size:15px">551 ms</text><text class="bf-tm" x="266.6" y="76.0" text-anchor="start" style="font-size:13px">↑ given up here, and discarded</text><text class="bf-ts" x="78.0" y="117.0" text-anchor="end" style="font-size:15px">0.5.36</text><rect x="90.0" y="94.0" width="268.1" height="36.0" style="fill:var(--bf-green-tint);stroke:var(--bf-green);stroke-width:1"/><text class="bf-t" x="224.1" y="117.0" text-anchor="middle" style="font-size:14px">decode 1.68 GB once</text><text class="bf-ts" x="366.1" y="117.0" text-anchor="start" style="font-size:15px">268 ms</text><line x1="90.0" y1="146.0" x2="690.0" y2="146.0" style="stroke:var(--bf-frame);stroke-width:1.0"/><line x1="90.0" y1="146.0" x2="90.0" y2="151.0" style="stroke:var(--bf-frame);stroke-width:1.0"/><text class="bf-tm" x="90.0" y="167.0" text-anchor="middle" style="font-size:13px">0</text><line x1="190.0" y1="146.0" x2="190.0" y2="151.0" style="stroke:var(--bf-frame);stroke-width:1.0"/><text class="bf-tm" x="190.0" y="167.0" text-anchor="middle" style="font-size:13px">100</text><line x1="290.0" y1="146.0" x2="290.0" y2="151.0" style="stroke:var(--bf-frame);stroke-width:1.0"/><text class="bf-tm" x="290.0" y="167.0" text-anchor="middle" style="font-size:13px">200</text><line x1="390.0" y1="146.0" x2="390.0" y2="151.0" style="stroke:var(--bf-frame);stroke-width:1.0"/><text class="bf-tm" x="390.0" y="167.0" text-anchor="middle" style="font-size:13px">300</text><line x1="490.0" y1="146.0" x2="490.0" y2="151.0" style="stroke:var(--bf-frame);stroke-width:1.0"/><text class="bf-tm" x="490.0" y="167.0" text-anchor="middle" style="font-size:13px">400</text><line x1="590.0" y1="146.0" x2="590.0" y2="151.0" style="stroke:var(--bf-frame);stroke-width:1.0"/><text class="bf-tm" x="590.0" y="167.0" text-anchor="middle" style="font-size:13px">500</text><line x1="690.0" y1="146.0" x2="690.0" y2="151.0" style="stroke:var(--bf-frame);stroke-width:1.0"/><text class="bf-tm" x="690.0" y="167.0" text-anchor="middle" style="font-size:13px">600</text><text class="bf-t" x="390.0" y="188.0" text-anchor="middle" style="font-size:14px">milliseconds for the call, ten threads</text></svg>
<figcaption>The two totals are measured: medians of 12 runs on the i9-10900K. The division of the upper bar is an
estimate, from the speed the first method reached on a file that fitted.</figcaption>
</figure>

The arithmetic agrees with the clock. In the same experiment the direct method ran at about 6.1 GB a second on a
file that fitted, so its first GiB should have taken about 177 ms. That leaves 374 ms for the second method, or about 4.5 GB a second. We had measured 4.6 for it a few releases
earlier. The lost time was ordinary decoding whose result nobody saw.

The second kind of failure was harder to notice, because nothing about the file looks large. One of our
test files is 15.9 MB of text. Its estimate was 147 kB too low, less than 1% of the output, and the shortfall
appeared only at the last block. On a virtual machine made to use the direct method, the decoder did nearly all of the work, and then did all of it
again. Removing the repeat brought the call to 0.49 of its time (0.459–0.518).

## 3. How can a buffer grow while ten threads write to it?

Growing a buffer usually means reserving a larger one and moving the contents across. With one thread that is
routine. With ten it is dangerous, since each of them holds the address of a stretch of the old buffer and may
be halfway through writing to it.

What makes a safe moment possible is the pause described in section 1. When a block does not fit, it has already been counted, and
none of its text has been written. Take a buffer of ten cells and three blocks that need four, three and five.

<figure class="bf-fig" id="outgrow">
<p class="bf-title">The third block does not fit</p>
<!-- fig:outgrow -->
<svg viewBox="0 0 720 264" role="img" aria-label="A buffer of ten cells holds block A, four cells, and block B, three. Block C needs five and three are left. Before 0.5.36 the buffer was discarded and all blocks decoded again. From 0.5.36 the buffer grows to fourteen cells, A and B stay, and C is written after them."><text class="bf-ts" x="60.0" y="20.0" text-anchor="start" style="font-size:14px">1  The guess was 10. A and B are written; C is known to need 5, and 3 are left.</text><rect x="60.0" y="32.0" width="440.0" height="32.0" style="fill:var(--bf-surface);stroke:var(--bf-frame);stroke-width:1"/><line x1="104.0" y1="32.0" x2="104.0" y2="64.0" style="stroke:var(--bf-vz-grid);stroke-width:1.0"/><line x1="148.0" y1="32.0" x2="148.0" y2="64.0" style="stroke:var(--bf-vz-grid);stroke-width:1.0"/><line x1="192.0" y1="32.0" x2="192.0" y2="64.0" style="stroke:var(--bf-vz-grid);stroke-width:1.0"/><line x1="236.0" y1="32.0" x2="236.0" y2="64.0" style="stroke:var(--bf-vz-grid);stroke-width:1.0"/><line x1="280.0" y1="32.0" x2="280.0" y2="64.0" style="stroke:var(--bf-vz-grid);stroke-width:1.0"/><line x1="324.0" y1="32.0" x2="324.0" y2="64.0" style="stroke:var(--bf-vz-grid);stroke-width:1.0"/><line x1="368.0" y1="32.0" x2="368.0" y2="64.0" style="stroke:var(--bf-vz-grid);stroke-width:1.0"/><line x1="412.0" y1="32.0" x2="412.0" y2="64.0" style="stroke:var(--bf-vz-grid);stroke-width:1.0"/><line x1="456.0" y1="32.0" x2="456.0" y2="64.0" style="stroke:var(--bf-vz-grid);stroke-width:1.0"/><rect x="60.0" y="32.0" width="176.0" height="32.0" style="fill:var(--bf-green-tint);stroke:var(--bf-green);stroke-width:1"/><text class="bf-t" x="148.0" y="53.0" text-anchor="middle" style="font-size:14px">block A</text><rect x="236.0" y="32.0" width="132.0" height="32.0" style="fill:var(--bf-green-tint);stroke:var(--bf-green);stroke-width:1"/><text class="bf-t" x="302.0" y="53.0" text-anchor="middle" style="font-size:14px">block B</text><text class="bf-tm" x="434.0" y="53.0" text-anchor="middle" style="font-size:13px">3 left</text><rect x="522.0" y="32.0" width="154.0" height="32.0" style="fill:var(--bf-blue-tint);stroke:var(--bf-blue);stroke-width:1;stroke-dasharray:5 4"/><text class="bf-t" x="599.0" y="53.0" text-anchor="middle" style="font-size:14px">C waits: 5</text><text class="bf-ts" x="60.0" y="104.0" text-anchor="start" style="font-size:14px">2  Before 0.5.36: everything is thrown away, and another method starts at A.</text><rect x="60.0" y="116.0" width="440.0" height="32.0" style="fill:var(--bf-surface);stroke:var(--bf-frame);stroke-width:1;stroke-dasharray:5 4"/><text class="bf-tm" x="280.0" y="137.0" text-anchor="middle" style="font-size:14px">A and B must be decoded again</text><text class="bf-ts" x="60.0" y="188.0" text-anchor="start" style="font-size:14px">3  From 0.5.36: the threads stop, the buffer grows, and C is written.</text><rect x="60.0" y="200.0" width="616.0" height="32.0" style="fill:var(--bf-surface);stroke:var(--bf-frame);stroke-width:1"/><line x1="104.0" y1="200.0" x2="104.0" y2="232.0" style="stroke:var(--bf-vz-grid);stroke-width:1.0"/><line x1="148.0" y1="200.0" x2="148.0" y2="232.0" style="stroke:var(--bf-vz-grid);stroke-width:1.0"/><line x1="192.0" y1="200.0" x2="192.0" y2="232.0" style="stroke:var(--bf-vz-grid);stroke-width:1.0"/><line x1="236.0" y1="200.0" x2="236.0" y2="232.0" style="stroke:var(--bf-vz-grid);stroke-width:1.0"/><line x1="280.0" y1="200.0" x2="280.0" y2="232.0" style="stroke:var(--bf-vz-grid);stroke-width:1.0"/><line x1="324.0" y1="200.0" x2="324.0" y2="232.0" style="stroke:var(--bf-vz-grid);stroke-width:1.0"/><line x1="368.0" y1="200.0" x2="368.0" y2="232.0" style="stroke:var(--bf-vz-grid);stroke-width:1.0"/><line x1="412.0" y1="200.0" x2="412.0" y2="232.0" style="stroke:var(--bf-vz-grid);stroke-width:1.0"/><line x1="456.0" y1="200.0" x2="456.0" y2="232.0" style="stroke:var(--bf-vz-grid);stroke-width:1.0"/><line x1="500.0" y1="200.0" x2="500.0" y2="232.0" style="stroke:var(--bf-vz-grid);stroke-width:1.0"/><line x1="544.0" y1="200.0" x2="544.0" y2="232.0" style="stroke:var(--bf-vz-grid);stroke-width:1.0"/><line x1="588.0" y1="200.0" x2="588.0" y2="232.0" style="stroke:var(--bf-vz-grid);stroke-width:1.0"/><line x1="632.0" y1="200.0" x2="632.0" y2="232.0" style="stroke:var(--bf-vz-grid);stroke-width:1.0"/><rect x="60.0" y="200.0" width="176.0" height="32.0" style="fill:var(--bf-green-tint);stroke:var(--bf-green);stroke-width:1"/><text class="bf-t" x="148.0" y="221.0" text-anchor="middle" style="font-size:14px">block A</text><rect x="236.0" y="200.0" width="132.0" height="32.0" style="fill:var(--bf-green-tint);stroke:var(--bf-green);stroke-width:1"/><text class="bf-t" x="302.0" y="221.0" text-anchor="middle" style="font-size:14px">block B</text><rect x="368.0" y="200.0" width="220.0" height="32.0" style="fill:var(--bf-blue-tint);stroke:var(--bf-blue);stroke-width:1"/><text class="bf-t" x="478.0" y="221.0" text-anchor="middle" style="font-size:14px">block C</text><text class="bf-tm" x="632.0" y="221.0" text-anchor="middle" style="font-size:13px">spare</text><text class="bf-t" x="60.0" y="252.0" text-anchor="start" style="font-size:14px">A and B are kept. C is not decoded again either: its text was only waiting for a place.</text></svg>
<figcaption>Conceptual. In the decoder a cell is a byte, a block is usually about 900,000 of them, and up to ten threads are
at work.</figcaption>
</figure>

The first two blocks fill seven cells. Three are left, and the third block needs five. At that point:

1. No thread is given anything new to do. Those already writing finish their blocks, all of which have a place.
2. When the last one has returned, nobody holds an address in the buffer, so it can be enlarged or replaced.
3. The threads start again from the same records. The third block's length is known and the work of decoding
   it is still in memory, so its text goes straight into the new space.

No block is decoded twice, including the one that did not fit. Other threads may have been working ahead on
later blocks, and what they had finished is kept as well.

This is also why the change needed no new unsafe code. In Rust, each thread borrows its own stretch of
the buffer, and the compiler refuses to let the buffer be replaced while any of those loans is outstanding. The
order above is the one it enforces.

## 4. Why not grow a little at a time?

The first version enlarged the buffer by half whenever it ran out. That is the standard recipe, and on
highly repetitive input it was slower than decoding twice. On a virtual machine, one such file took 17% longer
than before, and a longer one up to 36%.

Two costs had been left out. Each enlargement brings every thread to a halt, and a file whose blocks each produce far
more than their allowance needed between 8 and 18 of them. The new space also has to be filled with zeros before
Rust will let anyone write to it, and a single thread was doing that while the others waited.

The version we shipped avoids growing in three ways, tried in this order.

**Reserve the whole estimate, however large.** The ceiling is gone. This sounds reckless, but reserving memory
and using it are different things. The operating system hands out [addresses at once and memory only
when a page is first written](2026-12-22-when-returning-the-output-becomes-the-bottleneck.md#1-what-does-it-cost-to-write-to-new-memory),
already zeroed. An estimate that is too high costs addresses, which a 64-bit program has in abundance, and
the unused part is returned at the end. The estimate can still not exceed 24 times the size of the compressed file. For most large
files this is the whole remedy, and nothing ever grows.

**If the estimate is still too small, jump to a better one.** By then many blocks have been counted, and their
lengths say more about the file than its compressed size did. The decoder adds up the lengths it knows and assumes that every
other block is as long as the longest so far. If that comes to at least twice the present buffer, it moves to a new one of that size in a single step. The
system again supplies the space already zeroed, and only the part already written is copied.

**If the system refuses, ask for less.** Some programs run under a limit on their addresses. The first
reservation then falls back to the old 1 GiB, and each later request is halved towards the end of the
waiting block until one succeeds. Under a limit of 2.6 GB, the new code returned the 1.68 GB output. The previous
release ran out of memory even with 3.0 GB, while enlarging the buffer of its second attempt.

## 5. What did decoding once save?

We compared the change with release 0.5.35 on an Intel i9-10900K, in 12 paired rounds with every core available. The times are
for the call alone at ten threads, and a ratio below 1 means that the new code is faster.

| Output | Why the old attempt failed | Before → after (ms) | Time ratio (95% interval) |
| --- | --- | ---: | ---: |
| Wikidata, eight copies, 1.68 GB | above 1 GiB | 550.8 → 268.1 | 0.487 (0.483–0.491) |
| Wikidata, four copies, 839 MB | it did not | 137.9 → 137.3 | 0.991 (0.972–1.010) |
| A repeated pattern | above its estimate | 14.4 → 8.4 | 0.583 |
| Long runs of single bytes | above its estimate | 5.9 → 3.1 | 0.499 |
| Text | it did not | 14.8 → 14.5 | 0.984 (0.956–1.014) |

The results at 20 threads are much the same. The two files that already fitted are the controls, and neither shows a
change. A whole program also reads the file and checks the result. On that clock the largest output took 496 ms instead
of 773, a ratio of 0.640 (0.633–0.647).

The memory a program occupies did not rise. It was level on the largest output. On the repeated pattern it fell by
about a tenth and on the long runs by 30%.

**Eight copies of one file are a convenient test, but not a real one.** A better one turned up in two other experiments, which
happened to use 2.67 GB of Wikidata in which every block is different. On 23 December, with 0.5.35's
decoder, the call took a median of 1,167 ms. On 25 December, after this change, it took 693. The two were measured on
different days, and other changes had gone in between, so we offer the pair as support and not as a second ratio.

**Release comparisons do not show the gain at all.** The files we time at every release are at most 839 MB, and they had always fitted.
Between 0.5.35 and 0.5.36 they are level. Four copies at ten threads took 137.4 ms, and the ratio was 1.003
(0.987–1.018). The improvement in this post rests on the experiment above, and a reader of our release charts would
not know that anything had happened.

## 6. Where does it apply?

The direct method is used by one call, `decode_parallel` in Rust, and only where a program may use at least eight cores with
both hardware threads of each. The processor must have the vector instructions it needs, and the caller must ask for at least as many threads
as there are cores. We have measured it on one machine of that kind. Everywhere else the older method runs from the start, as it did before,
and that method never had this fault.

A program that reads its output in pieces has no use for any of this. It [never holds the whole
result](2026-12-17-in-memory-reader-one-block-at-a-time.md), so it has no size to guess.

The general point is about where a fallback begins. "Try the fast way, and otherwise use the safe one" is
a sound design, and it hides its cost well, because the output is right and the common case is fast. It is worth
asking what the fast way has already established by the time it fails. Here it had a gigabyte of
correct output and the exact size of the block that would not fit, which was everything it needed to carry on.

---

**Sources:**

- The acceptance experiment against 0.5.35: [readback](https://github.com/lmmx/mibz2/blob/29ce1ebc8/frontier/deltas/2026-12-24-contiguous-large-output-landed.md), with raw samples in the evidence bundle it names.
- The virtual-machine work, including the version that grew by half, the address-space limits and the text file that missed its estimate: [design and results](https://github.com/lmmx/mibz2/tree/29ce1ebc8/research/composition-probes/contiguous-large-output) and [the estimate's overshoot](https://github.com/lmmx/mibz2/blob/29ce1ebc8/frontier/deltas/2026-12-23-contiguous-large-output-estimate-overshoot.md).
- The 2.67 GB of distinct blocks: [the corpus](https://github.com/lmmx/mibz2/blob/29ce1ebc8/bench/wikidata-distinct.json), and the baseline builds of [the 23 December run](https://github.com/lmmx/mibz2/blob/29ce1ebc8/research/composition-probes/program-retained-ranks/README.md) and [the 25 December run](https://github.com/lmmx/mibz2/blob/29ce1ebc8/frontier/deltas/2026-12-25-front-ranks-adopt-readback.md). The call times are medians of 12, taken from the raw samples.
- The release comparison: [0.5.36 readback](https://github.com/lmmx/mibz2/blob/29ce1ebc8/frontier/deltas/2026-12-24-release-0-5-36-history-readback.md).
- The change: [#3628](https://github.com/lmmx/mibz2/pull/3628). The code at 0.5.36: [`src/placed/contiguous/budget.rs`](https://github.com/lmmx/mibz2/blob/v0.5.36/src/placed/contiguous/budget.rs).
