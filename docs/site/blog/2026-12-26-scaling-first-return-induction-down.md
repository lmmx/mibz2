---
title: "Scaling first-return induction down to two threads"
image: assets/social/blog-2026-12-26-scaling-first-return-induction-down.png
description: "Open decodes a block from the first returns of a small part of its rows, and bringing it to two threads cuts their Wikidata time by two fifths."
releases: ["0.5.37"]
---

<div class="post-hero" markdown>

<div class="post-hero-text" markdown>

[mibz2 · Research blog](index.md)
{: .post-kicker }

# Scaling first-return induction down to two threads

Open decodes a block from the first returns of a small part of its rows, and bringing it to two threads cuts their Wikidata time by two fifths.
{: .post-dek }

26 December 2026 · 8 min read · [Research result](#4-what-did-the-change-do)
{: .post-meta }

Shipped in mibz2 [0.5.37](../benchmarks/history.md#release-0-5-37) ([changelog](https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0537---2026-12-25))
{: .post-shipped }

</div>

<div class="post-hero-art"><img src="../assets/images/hero.svg" alt=""></div>

</div>

bzip2 compresses a file in separate blocks, so a second thread ought to nearly halve the time it takes to
decompress one. In December, mibz2's second thread was saving a tenth. A reader using one thread took
228 ms over our 210 MB test file, and with two threads it took 205. Four threads needed only 72.

The two threads shared the work well. What set them apart was the method they were given. mibz2 has several ways of undoing the sort
at the heart of bzip2, and chooses between them partly by the number of threads. The newest, which we call Open, keeps
a small part of each block's rows and works out, for each one, the next kept row that decoding will reach. That is its
*first return*, and building a smaller problem out of first returns is called *induction*. Open was introduced for many
threads, where shared cache is scarcest, and has been brought to smaller numbers as each was measured.

Release 0.5.37 brings it to two and three. At two threads the same file now takes 127 ms, and peak memory falls from 54 to
29 MB. The change to the program is a single number, so most of this post is about the two things around it.
[Section 2](#2-what-does-first-return-induction-avoid) shows what Open avoids doing, and [section 3](#3-why-did-open-start-at-eight-threads)
why it began with many threads and what allowed it to scale down. [Section 4](#4-what-did-the-change-do) has the
measurements, and [section 5](#5-does-a-repeated-sample-tell-the-truth) asks how far one test file can be trusted.

## 1. What did the gap look like?

This is the streaming reader, the call that takes a compressed file and hands back its contents a piece at a time. The
times are for the same Wikidata extract, before and after.

<figure class="bf-fig" id="kink">
<p class="bf-title">Two threads were barely faster than one</p>
<!-- fig:kink -->
<svg viewBox="0 0 720 292" role="img" aria-label="Bars of time by thread count for 0.5.36 and 0.5.37. One thread: 228 and 225 ms. Two: 205 and 127. Four: 72 and 72. Eight: 42 and 42."><line x1="70.0" y1="260.0" x2="700.0" y2="260.0" style="stroke:var(--bf-vz-grid);stroke-width:1.0"/><text class="bf-tm" x="62.0" y="265.0" text-anchor="end" style="font-size:13px">0</text><line x1="70.0" y1="216.0" x2="700.0" y2="216.0" style="stroke:var(--bf-vz-grid);stroke-width:1.0"/><text class="bf-tm" x="62.0" y="221.0" text-anchor="end" style="font-size:13px">50</text><line x1="70.0" y1="172.0" x2="700.0" y2="172.0" style="stroke:var(--bf-vz-grid);stroke-width:1.0"/><text class="bf-tm" x="62.0" y="177.0" text-anchor="end" style="font-size:13px">100</text><line x1="70.0" y1="128.0" x2="700.0" y2="128.0" style="stroke:var(--bf-vz-grid);stroke-width:1.0"/><text class="bf-tm" x="62.0" y="133.0" text-anchor="end" style="font-size:13px">150</text><line x1="70.0" y1="84.0" x2="700.0" y2="84.0" style="stroke:var(--bf-vz-grid);stroke-width:1.0"/><text class="bf-tm" x="62.0" y="89.0" text-anchor="end" style="font-size:13px">200</text><line x1="70.0" y1="40.0" x2="700.0" y2="40.0" style="stroke:var(--bf-vz-grid);stroke-width:1.0"/><text class="bf-tm" x="62.0" y="45.0" text-anchor="end" style="font-size:13px">250</text><text class="bf-t" x="70.0" y="20.0" text-anchor="start" style="font-size:14px">milliseconds for the 210 MB file</text><rect x="94.0" y="59.5" width="52.0" height="200.5" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="120.0" y="53.5" text-anchor="middle" style="font-size:14px">228</text><rect x="150.0" y="61.8" width="52.0" height="198.2" style="fill:var(--bf-green-tint);stroke:var(--bf-green);stroke-width:1"/><text class="bf-ts" x="176.0" y="55.8" text-anchor="middle" style="font-size:14px">225</text><text class="bf-t" x="148.0" y="280.0" text-anchor="middle" style="font-size:14px">1 thread</text><rect x="250.0" y="79.7" width="52.0" height="180.3" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="276.0" y="73.7" text-anchor="middle" style="font-size:14px">205</text><rect x="306.0" y="148.7" width="52.0" height="111.3" style="fill:var(--bf-green-tint);stroke:var(--bf-green);stroke-width:1"/><text class="bf-ts" x="332.0" y="142.7" text-anchor="middle" style="font-size:14px">127</text><text class="bf-t" x="304.0" y="280.0" text-anchor="middle" style="font-size:14px">2 threads</text><rect x="406.0" y="197.1" width="52.0" height="62.9" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="432.0" y="191.1" text-anchor="middle" style="font-size:14px">72</text><rect x="462.0" y="196.8" width="52.0" height="63.2" style="fill:var(--bf-green-tint);stroke:var(--bf-green);stroke-width:1"/><text class="bf-ts" x="488.0" y="190.8" text-anchor="middle" style="font-size:14px">72</text><text class="bf-t" x="460.0" y="280.0" text-anchor="middle" style="font-size:14px">4 threads</text><rect x="562.0" y="223.0" width="52.0" height="37.0" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="588.0" y="217.0" text-anchor="middle" style="font-size:14px">42</text><rect x="618.0" y="223.0" width="52.0" height="37.0" style="fill:var(--bf-green-tint);stroke:var(--bf-green);stroke-width:1"/><text class="bf-ts" x="644.0" y="217.0" text-anchor="middle" style="font-size:14px">42</text><text class="bf-t" x="616.0" y="280.0" text-anchor="middle" style="font-size:14px">8 threads</text><rect x="430.0" y="9.0" width="14.0" height="14.0" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-t" x="451.0" y="21.0" text-anchor="start" style="font-size:14px">0.5.36</text><rect x="530.0" y="9.0" width="14.0" height="14.0" style="fill:var(--bf-green-tint);stroke:var(--bf-green);stroke-width:1"/><text class="bf-t" x="551.0" y="21.0" text-anchor="start" style="font-size:14px">0.5.37</text></svg>
<figcaption>Measured on an i9-10900K: medians of ten runs of each published release, with one processor core for each
thread. Lower is better.</figcaption>
</figure>

The times for 0.5.36 are hard to explain as a scaling problem. Going from one thread to two saved 10%, and going from two
to four saved 65%. When threads get in one another's way, the first ones added usually help most and the later ones
least. A step in the wrong place suggests that the thread count is choosing between different programs.

It was. With one thread the reader looked at each block and picked the method that suited it, which for most of this
file is Open. With four or more it used Open for every block that qualified. Two and three threads were the counts Open had not yet reached.

## 2. What does first-return induction avoid?

For each block, bzip2 sorts all rotations of the text and stores only the last column of the sorted table. Decoding means
finding the way back through it. Every row leads to one other row, and following those links from the right
starting place spells the text, one letter at a time. Each step has to wait for the one before, which makes the
plain method slow.

The shortcut that all of mibz2's faster methods use is that equal letters sit together in the column, in *runs*, and the
rows of a run travel together. If twenty neighbouring rows hold the same letter, they lead to twenty neighbouring rows. So the
decoder can deal with the run as one piece and join it to the piece that comes next, which does the work of twenty
steps at once.

The methods differ in which runs they treat this way. Here is the column for the text `bananabandana`, with the starting
row, number 6, set apart.

<figure class="bf-fig" id="pieces">
<p class="bf-title">What each method has to join</p>
<!-- fig:pieces -->
<svg viewBox="0 0 720 216" role="img" aria-label="The column nndnbbaanaaaa cut into eight pieces, with row 6 on its own. The older method joins all eight. Open keeps rows 2, 3, 6 and 8 and joins the other four pieces: rows 0 to 1, 4 to 5, 7, and 9 to 12."><text class="bf-tm" x="102.0" y="16.0" text-anchor="middle" style="font-size:13px">0</text><text class="bf-tm" x="146.0" y="16.0" text-anchor="middle" style="font-size:13px">1</text><text class="bf-tm" x="190.0" y="16.0" text-anchor="middle" style="font-size:13px">2</text><text class="bf-tm" x="234.0" y="16.0" text-anchor="middle" style="font-size:13px">3</text><text class="bf-tm" x="278.0" y="16.0" text-anchor="middle" style="font-size:13px">4</text><text class="bf-tm" x="322.0" y="16.0" text-anchor="middle" style="font-size:13px">5</text><text class="bf-tm" x="366.0" y="16.0" text-anchor="middle" style="font-size:13px">6</text><text class="bf-tm" x="410.0" y="16.0" text-anchor="middle" style="font-size:13px">7</text><text class="bf-tm" x="454.0" y="16.0" text-anchor="middle" style="font-size:13px">8</text><text class="bf-tm" x="498.0" y="16.0" text-anchor="middle" style="font-size:13px">9</text><text class="bf-tm" x="542.0" y="16.0" text-anchor="middle" style="font-size:13px">10</text><text class="bf-tm" x="586.0" y="16.0" text-anchor="middle" style="font-size:13px">11</text><text class="bf-tm" x="630.0" y="16.0" text-anchor="middle" style="font-size:13px">12</text><text class="bf-tm" x="70.0" y="16.0" text-anchor="end" style="font-size:13px">row</text><text class="bf-ts" x="80.0" y="48.0" text-anchor="start" style="font-size:15px">The older method: all eight pieces are joined</text><rect x="80.0" y="58.0" width="88.0" height="34.0" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="102.0" y="81.0" text-anchor="middle" style="font-size:17px">n</text><text class="bf-ts" x="146.0" y="81.0" text-anchor="middle" style="font-size:17px">n</text><rect x="168.0" y="58.0" width="44.0" height="34.0" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="190.0" y="81.0" text-anchor="middle" style="font-size:17px">d</text><rect x="212.0" y="58.0" width="44.0" height="34.0" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="234.0" y="81.0" text-anchor="middle" style="font-size:17px">n</text><rect x="256.0" y="58.0" width="88.0" height="34.0" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="278.0" y="81.0" text-anchor="middle" style="font-size:17px">b</text><text class="bf-ts" x="322.0" y="81.0" text-anchor="middle" style="font-size:17px">b</text><rect x="344.0" y="58.0" width="44.0" height="34.0" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="366.0" y="81.0" text-anchor="middle" style="font-size:17px">a</text><rect x="388.0" y="58.0" width="44.0" height="34.0" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="410.0" y="81.0" text-anchor="middle" style="font-size:17px">a</text><rect x="432.0" y="58.0" width="44.0" height="34.0" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="454.0" y="81.0" text-anchor="middle" style="font-size:17px">n</text><rect x="476.0" y="58.0" width="176.0" height="34.0" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="498.0" y="81.0" text-anchor="middle" style="font-size:17px">a</text><text class="bf-ts" x="542.0" y="81.0" text-anchor="middle" style="font-size:17px">a</text><text class="bf-ts" x="586.0" y="81.0" text-anchor="middle" style="font-size:17px">a</text><text class="bf-ts" x="630.0" y="81.0" text-anchor="middle" style="font-size:17px">a</text><text class="bf-ts" x="80.0" y="128.0" text-anchor="start" style="font-size:15px">Open: four rows are kept, and only four pieces are joined</text><rect x="80.0" y="138.0" width="88.0" height="34.0" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="102.0" y="161.0" text-anchor="middle" style="font-size:17px">n</text><text class="bf-ts" x="146.0" y="161.0" text-anchor="middle" style="font-size:17px">n</text><rect x="168.0" y="138.0" width="44.0" height="34.0" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-ts" x="190.0" y="161.0" text-anchor="middle" style="font-size:17px">d</text><rect x="212.0" y="138.0" width="44.0" height="34.0" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-ts" x="234.0" y="161.0" text-anchor="middle" style="font-size:17px">n</text><rect x="256.0" y="138.0" width="88.0" height="34.0" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="278.0" y="161.0" text-anchor="middle" style="font-size:17px">b</text><text class="bf-ts" x="322.0" y="161.0" text-anchor="middle" style="font-size:17px">b</text><rect x="344.0" y="138.0" width="44.0" height="34.0" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-ts" x="366.0" y="161.0" text-anchor="middle" style="font-size:17px">a</text><rect x="388.0" y="138.0" width="44.0" height="34.0" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="410.0" y="161.0" text-anchor="middle" style="font-size:17px">a</text><rect x="432.0" y="138.0" width="44.0" height="34.0" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-ts" x="454.0" y="161.0" text-anchor="middle" style="font-size:17px">n</text><rect x="476.0" y="138.0" width="176.0" height="34.0" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-ts" x="498.0" y="161.0" text-anchor="middle" style="font-size:17px">a</text><text class="bf-ts" x="542.0" y="161.0" text-anchor="middle" style="font-size:17px">a</text><text class="bf-ts" x="586.0" y="161.0" text-anchor="middle" style="font-size:17px">a</text><text class="bf-ts" x="630.0" y="161.0" text-anchor="middle" style="font-size:17px">a</text><rect x="80.0" y="192.0" width="14.0" height="14.0" style="fill:var(--bf-steel-tint);stroke:var(--bf-steel);stroke-width:1"/><text class="bf-t" x="101.0" y="204.0" text-anchor="start" style="font-size:14px">piece to be joined</text><rect x="280.0" y="192.0" width="14.0" height="14.0" style="fill:var(--bf-amber-tint);stroke:var(--bf-amber);stroke-width:1"/><text class="bf-t" x="301.0" y="204.0" text-anchor="start" style="font-size:14px">row kept, for the final walk</text></svg>
<figcaption>Worked by hand. In this tiny example a run counts as short if it is one row long. In the decoder the limit
is 16 rows.</figcaption>
</figure>

**The older method joins every piece.** It keeps a record for each one in two orders, 28 bytes for the pair, and works
through both orders until nothing is left. A long run repays that well. A run of a single row costs just as much and
saves nothing, and most runs are short.

**Open joins only the long runs.** The rows of short runs are kept as they are, and each will become one stop on
a final walk. Between one kept row and the next, the path lies entirely in long runs, which have already been
joined, so a single hop writes everything along the way. The far end of the hop is the row's first return. The older method belongs to
the same [theory of induction](2026-11-15-induction-width.md), but shrinks the problem one step at a time until a single row is left, where Open
chooses its rows at the start. [An earlier post](2026-11-19-open-returns.md) follows this
example to the end, and [the film](2026-12-26-how-bzip2-decompression-works-a-film.md) shows the method in motion on another small text.

On real data the difference is large. We counted both methods' work on the 196 blocks of the test file where one
directly replaces the other. An average block has about 56,600 pieces, and so 1.6 MB of records in the older method. In Open
about 3,300 of those pieces are joined. The other side of the bargain is that about 102,000 rows, 11% of the block, are kept for the walk.

Some blocks have too many runs for the older method. For those the decoder fell back on a plain table with an entry
for each of the block's 900,000 rows, and followed 32 chains through it at once to hide the waiting. Open accepts more of these
blocks, and there it replaces the whole table.

## 3. Why did Open start at eight threads?

The dividing line was drawn for a different reason. In November we built a variant of the older method that
[used less memory and more instructions](2026-11-16-lazy-letters.md). With many threads sharing one cache, the smaller memory won. With few
threads there is cache to spare, and the extra instructions made it slower: by 9% at four threads. So the variant was switched
on from eight threads up, and that was the right decision.

A few days later Open arrived and took the variant's place, on the same side of the line. The number eight
came with it. But Open does not make the same trade. It turned out to be both faster and smaller with few threads, so the reason
for the line no longer held.

The lower thread counts were then recovered one group at a time. A single thread got its per-block choice in 0.5.28, and by 0.5.30 Open
was the rule from four threads to seven. Two and three might have been included sooner, but an early attempt to change one, two and three
together had failed its test on 2 December. With one thread, ordinary text came out 2.4% slower, and our rules reject a loss like that. The
rejection was recorded against the whole package.

The way forward was to test the parts separately. The loss was in the one-thread path, which is separate code. Two
and three workers had passed every check they were given, so that part was tested again alone.

## 4. What did the change do?

The experiment compared the reader with and without this change, and nothing else, in 24 paired rounds on the i9. Ratios are new time over
old, with 95% intervals.

| Input | Threads | Before → after (ms) | Time ratio | Peak memory ratio |
| --- | ---: | ---: | ---: | ---: |
| Wikidata, 210 MB | 2 | 165.4 → 96.4 | 0.582 (0.559–0.605) | 0.54 |
| | 3 | 126.2 → 67.5 | 0.525 (0.503–0.548) | 0.44 |
| Wikidata, four copies | 2 | 640.4 → 370.5 | 0.584 (0.574–0.594) | 0.61 |
| | 3 | 458.0 → 254.5 | 0.560 (0.553–0.566) | 0.50 |
| Wikidata, 1,200 different blocks | 2 | 862.9 → 586.1 | 0.670 (0.655–0.687) | 0.82 |
| | 3 | 664.1 → 407.4 | 0.606 (0.595–0.618) | 0.79 |
| Text | 2 | 16.4 → 16.7 | 1.015 (1.001–1.030) | 1.00 |
| | 3 | 15.7 → 15.9 | 1.007 (0.991–1.024) | 1.00 |

Processor time fell almost as much as elapsed time, by 28 to 43% on the Wikidata inputs. That is what one would expect if
each thread has less to do, and not if the threads were merely waiting less. We have not measured how the
saving divides between fewer joins, smaller records and fewer visits to memory.

**The released version says the same about two threads.** Release 0.5.37 also changed how many workers are started at ten and
twelve threads, so its comparison with 0.5.36 measures the release and not this change. At two threads, where
nothing else differs, the ratio was 0.606 (0.590–0.624). That benchmark confines the program to one core for each
thread, and its times are 205 and 127 ms where the experiment's were 165 and 96. The two sets should not be mixed. The release benchmark has no run at three threads, so the figures for three come only from the
experiment.

The gain also reaches `decode_parallel`, the call that returns the whole output at once, because at two threads it
uses the same workers. Its time in the release comparison was 0.648 of the previous one (0.633–0.663).

**Text pays a little.** Its runs are too short for Open, so its blocks are examined, refused and decoded as before.
At two threads that shows as 1.5%, about 0.3 ms, and at three the difference is within the noise. Three other test files, of random
data, binary records and long runs, show no change. Our automatic benchmark also reported a loss at four threads, on
a repeated pattern: 5.1% (0.6–9.8%), or about 1 ms. Nothing that runs at four threads was altered. We have not explained the reading, so it
stands in the record.

## 5. Does a repeated sample tell the truth?

The first two inputs in the table are the same 210 MB, once and four times over. The third is a longer stretch of
Wikidata in which every block is different, and it gains less. Counting the blocks shows why.

In the 210 MB sample, Open takes over 233 blocks. For 196 of them it replaces the older joining method, and for 37 the full
table. We then looked at three separate stretches of the file that the different blocks come from. There Open takes 115 blocks, and **all 115 replace
the full table**. The newer extract has more short runs, so its blocks were already beyond what the older
method would accept.

So the inputs do not measure the same thing. The first is mostly a comparison of Open with the method described in section 2, and the third is a
comparison with a different one. Open also has more to do on the different blocks, where it keeps 23% of the rows and not 13%. A gain
of two fifths is a fact about our usual sample. For other Wikidata, the third that the different blocks gained at two threads is
the safer expectation.

## 6. What is left?

Two threads now take 0.56 of the time of one on this file, and four take 0.32. The step is gone. One case remains on the older method:
the parallel reader when it is asked for a single worker. The ordinary one-thread reader does not go that way.

It is common for a program to choose its method by thread count, by size or by processor, with limits that were
measured carefully once. Each of those limits is a statement about two particular methods. When one of
them is replaced by something better, the limit is worth measuring again. A curve with a step that the hardware does not explain is a good place
to look.

---

**Sources:**

- The experiment: [readback](https://github.com/lmmx/mibz2/blob/29ce1ebc8/frontier/deltas/2026-12-24-low-thread-worker-only-i9-readback.md) and [its design, fixed in advance](https://github.com/lmmx/mibz2/blob/29ce1ebc8/research/low-thread-worker-only-adopt/ADOPTION.md).
- What Open replaces, block by block: [the census](https://github.com/lmmx/mibz2/blob/29ce1ebc8/research/low-thread-worker-only-adopt/ROUTES.md) and [its counts](https://github.com/lmmx/mibz2/blob/29ce1ebc8/research/low-thread-worker-only-adopt/routes.csv). The averages per block are totals divided by 196.
- The release comparisons: [streaming reader](https://github.com/lmmx/mibz2/blob/29ce1ebc8/frontier/deltas/2026-12-25-release-0-5-37-scaling-readback.md) and [whole output](https://github.com/lmmx/mibz2/blob/29ce1ebc8/frontier/deltas/2026-12-25-release-0-5-37-history-readback.md). The figure uses the [raw runs](https://github.com/lmmx/mibz2/tree/29ce1ebc8/bench/release-scaling/2026-12-25-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.37).
- The rejected attempt of 2 December: [readback](https://github.com/lmmx/mibz2/blob/29ce1ebc8/frontier/deltas/2026-12-02-low-thread-open-i9-stop.md).
- The changes: [#3047](https://github.com/lmmx/mibz2/pull/3047) (one thread, 0.5.28), [#3468](https://github.com/lmmx/mibz2/pull/3468) (four to seven, 0.5.30) and [#4028](https://github.com/lmmx/mibz2/pull/4028) (two and three, 0.5.37).
