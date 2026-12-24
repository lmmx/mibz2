[mibz2 · Research blog](<https://lmmx.github.io/mibz2/pr-preview/pr-4018/blog/index.md>)

# Using a block's unwritten output as its own scratch space

Memory that will soon be overwritten is free until then, and borrowing it as scratch cuts mibz2's decoding time on Wikidata by 12% at eight threads.

22 December 2026 · 12 min read · [Research result](<#4-what-did-it-buy>)

Shipped in mibz2 [0.5.25](<https://lmmx.github.io/mibz2/pr-preview/pr-4018/benchmarks/history/#release-0-5-25>) ([changelog](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0525---2026-12-14>))

A function that produces a large result usually needs two pieces of memory: a buffer for the result, and some scratch space to work in. The two are normally allocated apart. Yet for most of the function's run a good part of the result buffer holds nothing. It has been allocated, it will be overwritten, and until that happens nobody would notice if it were used for something else.

mibz2, our bzip2 decoder, now does its working in that empty part. While it decodes a block it writes its temporary data into the end of the block's own output buffer, and the finished text then grows from the front and replaces it. Since release 0.5.25 this has been the default on repetitive data such as a Wikidata dump. On our ten-core test machine that release takes 12% less time than the one before it when asked for eight threads, and 8 to 9% less at ten. Its peak memory at ten threads and above is about 4 to 5% lower.

The idea applies to any program that fills a buffer in order, and it has one rule: never overwrite something you still need. [Section 1](<#1-what-does-the-decoder-need-to-write-down>) explains what mibz2 has to write down. [Section 2](<#2-a-32-byte-block-from-start-to-finish>) follows a 32-byte block through the whole process, and [section 3](<#3-what-if-the-space-runs-out>) argues why the output is right even when the space runs out. Only then does the post turn to speed. The gain looked at first as though it came and went with the number of threads, and [section 4](<#4-what-did-it-buy>) shows what it depends on instead. [Section 5](<#5-why-not-simply-give-each-worker-more-scratch>) asks why borrowed memory should be faster than memory of one's own.

## 1\. What does the decoder need to write down?

bzip2 compresses text in blocks of up to 900,000 bytes, and scrambles each one with the [Burrows–Wheeler transform](<https://en.wikipedia.org/wiki/Burrows–Wheeler_transform>) so that repeated letters end up side by side. A decoder has to undo the scrambling. The text comes back by following a chain of links through a table, where each link says which entry comes next.

On repetitive data mibz2 uses a method called [Open](<https://lmmx.github.io/mibz2/pr-preview/pr-4018/blog/2026-11-19-open-returns/index.md>), which shortens that chain. It keeps only a tenth to an eighth of the table's entries on Wikidata, and gives each kept entry a **word**: the run of bytes the decoder would have read before reaching the next kept entry. The text is then those words, joined in the order the chain visits them. The earlier post works through how the words are found. Here only the two kinds of temporary data matter:

- **The words, while they are being built.** Long words are made by joining shorter ones, so the decoder needs somewhere to keep every piece until the last join. The finished words then go into a compact dictionary, and the pieces are no longer needed.
- **The order of the words.** Following the chain is slow, because each step waits for the table entry the last step named. mibz2 therefore starts at 96 points spread along the table and follows eight stretches of the chain at once, so eight memory reads can overlap. We call the whole pass the **tour**. The stretches finish in no useful order, so the tour can't write text as it goes. It records a two-byte **code** for each word instead, in **pages** of 256 codes, and the text is spelled from the pages once their order is known.

Neither is large for one block. On average the pages of a large Wikidata block take about 250 KB. But a decoder with eight workers is decoding eight blocks at once, and our first research versions, which kept generous separate buffers for both, added about 2.5 MB of scratch to every worker. All of it competes for the cache the workers share, which on this machine is 20 MB.

Meanwhile each worker was also holding a 900 KB buffer for the text it had not written yet.

## 2\. A 32-byte block, from start to finish

Take a block whose text is `the cat sat on the mat and ran!!`, which is 32 bytes. Suppose Open has cut it into words of at most four bytes, with these codes:

| code | word | code | word |
| :---: | :--- | :---: | :--- |
| a | `the·` | e | `mat` |
| b | `cat·` | f | `·and` |
| c | `sat·` | g | `·ran` |
| d | `on·` | h | `!` |

The dots stand for spaces. The text is then ten codes, `ab cd ae fg hh`. To keep the example small, a code takes one byte here and a page holds two codes, so the block needs five pages. In the figure they are p1 to p5, in the order of the text.

One output buffer at four moments

Conceptual, drawn from the 0.5.25 source. Panels 2 to 4 are the worked example, one cell a byte. Panel 1 is not to scale: a real block's words take up far less of its buffer than this tiny example's would.

**Building the words.** The front of the buffer is already in use at this point. It holds the lists of kept entries, which the decoder will need again shortly. Everything after them is free, so the pieces of words are written there. Once the dictionary is complete, the pieces are finished with. The lists are read one last time to build the table of links, and then the whole buffer is free.

**Recording the tour.** Pages are handed out from the end of the buffer towards the front, each to whichever stretch of the chain needs one next. That is why the pages in panel 2 are out of order. Our ten codes fill bytes 22 to 31, and bytes 0 to 21 are empty.

**Spelling the text.** The decoder now reads the pages in text order and writes words from byte 0 upwards. Two things are true from here on. The text grows towards the codes, and the codes still to be read must survive until they are.

It would be natural to assume that the text is safe as long as it stops short of byte 22, but there is a complication. Copying a word of varying length is slow, so the decoder copies a fixed four bytes every time and advances by the word's true length. The next word covers the surplus. Writing `mat` therefore touches four bytes, although only three of them are kept. (The real decoder copies 16 bytes. A longer word is copied at its true length, and the bound is checked again for each one.)

So before each page, the decoder asks how far that page could possibly reach. Two words of at most four bytes can reach eight bytes past the current position, and that must not go beyond byte 22:

| page | text written so far | furthest it could reach | at most 22? |
| --- | ---: | ---: | --- |
| p1, `the cat` | 0 | 8 | yes, spell it |
| p2, `sat on` | 8 | 16 | yes, spell it |
| p3, `the mat` | 15 | 23 | no |

The refusal at p3 is not overcautious. `the` would fill bytes 15 to 18 and `mat` bytes 19 to 21, which looks harmless, but the surplus fourth byte of `mat` would land on byte 22. That is the first code of p5, still unread. The end of the block would have come out wrong.

At this point the decoder moves the six codes it has left out of the buffer, in reading order. They go into the table of links, which the tour has finished with. There is always room: the tour records one code for each entry in that table, and a code is smaller than an entry. Nothing of value now remains in the buffer, and the rest of the text is spelled without looking out for anything.

A real block goes the same way. In a census of Wikidata on a cloud machine, the text met the codes about 72% of the way through a block, with some 68 KB of codes left to move. The check costs one comparison for each page of 256 codes, instead of one for each word. All that the tour keeps from one block to the next is a 2 KB list of which page follows which.

## 3\. What if the space runs out?

The example fitted. Some blocks will not, so the decoder needs an answer for them, and the answer has to give exactly the same bytes. This section is an argument about correctness, and none of it depends on how fast anything runs.

**The words may not fit.** The free space may be too small to start with, or the pieces may overflow it halfway. The decoder then abandons the attempt and builds the block's words the way the previous release did, in memory of its own. That is safe because of when the decision falls. The attempt writes its pieces only beyond the lists, so the lists are intact, and it puts nothing in the dictionary until every piece has fitted. The older method therefore starts from the same inputs it would have had if the new one had never run. In our Wikidata sample none of the 233 large blocks needed it.

**The tour may not apply.** A block may be too small to hold the pages, or the 96 stretches may turn out not to form a single loop through every kept entry. The decoder discovers this before it has spelled any text. It has altered only the 96 table entries that mark where stretches begin, so it puts those back and hands the table to the previous release's walk.

**After the codes have moved, there is no way back.** This is the case that caught us. Moving the codes overwrites the table of links, and the older walk needs that table. Our research version could still give up after the move, and hand over a table that no longer held links. Wikidata never triggers it. An independent review before release did, with files built for the purpose. In those, the kept entries form one loop, but some of the discarded ones form loops of their own, so the words come to fewer bytes than the block should have. No ordinary compressor would write such a block, but the original bzip2 accepts it. The output was wrong, and the checksum bzip2 stores with every block rejected it.

The repair was to remove the choice. Once spelling has begun, the decoder always finishes the block itself, following the original bzip2's treatment of such blocks, which is to repeat the short text until the block is full. Every remaining way out now comes before the first irreversible write.

What supports this is an argument, some tests and a safety net, but not a machine-checked proof. The tests include blocks built like the reviewer's, every small block of two or three letters up to a fixed size, and damaged files that must fail in the same way as before. The code released in 0.5.25 for both steps is also entirely safe Rust, so a mistake in the page rule could have produced a wrong byte or a panic, but never a write outside the buffer. (Later releases rewrote the inner loop in unsafe Rust for speed, under the same page rule.)

## 4\. What did it buy?

We compared 0.5.25 with 0.5.24 three times on an Intel i9-10900K, which has ten cores that can run twenty threads. All three runs streamed the same 210 MB of decompressed Wikidata: an adoption test before the change was merged, a check before the release, and a scaling run after it. (The adoption test compared the development versions just before and after the change.)

By number of threads, the result looked erratic. The two release runs found 12% less time at eight threads, 8 to 9% at ten and about 5% at twelve. At one, two, four, sixteen and twenty they found nothing clear. The adoption test disagreed: it found 15% less time at four threads, and only 3 to 4% less at eight and ten.

The number of threads asked for is the wrong thing to look at, though. On this machine 0.5.25 chose how many workers to run, and *which method they used*, from the thread count and from whether the process was restricted to particular cores. Confined to eight cores it ran six workers, and confined to ten it ran seven, which left cores for its other threads. Free to use the whole machine, it ran eight for any request of eight threads or more. The release runs confined it up to ten threads, and the adoption test never did. Grouping the same measurements by the workers that ran the changed code gives a much simpler picture.

The saving in processor time is steady; the saving in elapsed time is not

Measured: 0.5.25 over 0.5.24 on 210 MB of decoded Wikidata, i9-10900K. Each mark is the mean of paired rounds (24 in the adoption test, 12 in the release check, 10 after release) with its 95% interval. The worker counts are read from the 0.5.25 source, not from the runs. The small numbers are the threads asked for.

**Where the changed code does not run, we see no clear change.** At one and two threads mibz2 used a different method in both releases. The same is true at four threads when the process is confined to four cores, as it was in both release runs. The adoption test left the process free to use every core, where the source has it run four workers on Open. A plausible explanation of the disagreement at four threads is therefore that the two tests timed different decoding methods. The elapsed times are consistent with that: the older version took 76 ms when free and 133 ms when confined. **This explanation is unconfirmed.** We read it from the source, and no experiment has run both settings side by side. Ordinary text is unaffected for a similar reason, since its repeats are too short for Open and its blocks go elsewhere. (The adoption test did find text 2% faster at one thread, where Open never runs, and the release check did not reproduce it.)

**Where it does run, it saves 10 to 14% of the processor time,** at every worker count. That is the lower panel, and it is nearly flat.

**The elapsed time saved shrinks as workers are added,** from 15% with four workers to between 1 and 6% with eight. At sixteen and twenty threads the intervals do not rule out no saving at all. But every request from twelve threads up ran the same eight-worker decoder, so the differences between them are best read as noise and not as a gain that stops at twelve.

**Peak memory falls a little,** by about 2 MB in 46 at ten threads and above.

We infer the reason for the shrinking gain from its shape. In this streaming decoder a single thread reads the compressed file in order and feeds all the workers. [Measurements of an earlier release](<https://lmmx.github.io/mibz2/pr-preview/pr-4018/blog/2026-11-28-four-lanes-forward/index.md>) imply that this thread needs 43 to 45 ms for this much data. With seven or eight workers 0.5.25 finishes in 44 to 52 ms, so there is little left for quicker workers to save. The worker counts also differ in how the process was confined, so this is an explanation that fits, and not one we have isolated.

## 5\. Why not simply give each worker more scratch?

Part of the saving comes from the techniques themselves: joining words directly, and following eight stretches of the chain at once. They would work in separate memory too. So how much does it matter that the memory is borrowed?

An experiment made just before the release comes close to answering that. It used an experimental version of the decoder with no single feeding thread, so that nothing hid the workers' speed. In it we compared six ways of combining these techniques. One borrowed the output buffer. The other five kept their pages, the pieces of their words or both in memory of their own.

| scratch memory | time, 4 threads | 10 threads | 20 threads | memory traffic, 10 threads |
| --- | ---: | ---: | ---: | ---: |
| borrowed from the output | 0.86 | 0.86 | 0.89 | 0.90 |
| its own (five versions) | 0.86–0.87 | 0.91–0.96 | 1.02–1.05 | 1.22–1.42 |

These figures are ratios to the decoder without either technique, over 12 paired rounds on 839 MB of decoded Wikidata and the same i9. Memory traffic is what the processor's memory controllers counted passing to and from main memory. A seventh version, which had no tour, saved no time at ten threads and is left out.

With four threads all six are equally good, which suggests that they do the same amount of work. With ten the borrowed version is ahead. With twenty it still takes 11% less time than the decoder it started from, while the other five take slightly more. The traffic column separates them in the same way.

Our explanation is that separate scratch pushes useful data out of the shared cache. Each worker's extra pages displace something that must then be fetched again. The borrowed bytes add nothing to displace it with, because the worker was about to write to those same addresses anyway. This too is an inference. We counted traffic and time, not cache misses, and we did so in the experimental decoder and not in the released one. It does agree with [an earlier experiment](<https://lmmx.github.io/mibz2/pr-preview/pr-4018/blog/2026-11-28-shrinking-worker-scratch-speeds-the-scanner/index.md>), where shrinking the workers' scratch sped up a different thread that shared their cache.

## 6\. When can a program borrow its own output?

Nothing here is particular to bzip2. A parser, an encoder or a sort that fills a buffer from one end has an empty stretch at the other, and three questions decide whether it can be used:

1. **Can you bound the next write?** The bound must cover what the code touches, which may be more than what it keeps. In our example a single surplus byte was the danger.
2. **Where does the temporary data go when the two meet?** There may be other memory whose contents have just expired, as our table of links had.
3. **What does your fallback need, and have you overwritten it yet?** Every decision to give up has to come before the first write that destroys what the fallback would read. We got this one wrong first.

There is a fourth condition, which later work ran into: the output buffer has to exist. mibz2 can also [return a whole file as one contiguous result](<https://lmmx.github.io/mibz2/pr-preview/pr-4018/blog/2026-12-22-when-returning-the-output-becomes-the-bottleneck/index.md>), and there the aim is to write each block straight into its final place. That place depends on the lengths of all the blocks before it. Since release 0.5.33, on the machines and thread counts that take this route, the decoder makes the same tour and records the same pages, but keeps them in a small buffer of their own. It works out the block's exact length from them, and spells the text once its place in the result is known. The tour described here is the foundation of that route, even though the pages had to move out again.

What remains open is how far the gain travels. Every timing here comes from one processor model. The saving in processor time should appear on others, but how much of it turns into elapsed time will depend on whether something else, like our feeding thread, sets the pace.

---

**Sources:**

- The code as released in 0.5.25: [building words in the output's tail](<https://github.com/lmmx/mibz2/blob/v0.5.25/src/open/endpoint/out_scratch_flat.rs>), [the tour and the page rule](<https://github.com/lmmx/mibz2/blob/v0.5.25/src/open/out_tail_tour.rs>), and [the choice of workers and method](<https://github.com/lmmx/mibz2/blob/v0.5.25/src/parallel.rs>). Made the default in [\#3253](<https://github.com/lmmx/mibz2/pull/3253>).
- The review finding and its repair, the tests, and the port: [production port record](<https://github.com/lmmx/mibz2/blob/908b157b/research/composition-probes/osf-production-port/README.md>), [\#3237](<https://github.com/lmmx/mibz2/pull/3237>).
- Adoption test: [registration](<https://github.com/lmmx/mibz2/blob/908b157b/research/composition-probes/osf-production-port/adopt/ADOPTION.md>) and [result](<https://github.com/lmmx/mibz2/blob/908b157b/frontier/deltas/2026-12-13-osf-adopt-readback.md>). Release check: [result](<https://github.com/lmmx/mibz2/blob/908b157b/frontier/deltas/2026-12-14-release-0-5-25-osf-readback.md>). Scaling after release: [result](<https://github.com/lmmx/mibz2/blob/908b157b/frontier/deltas/2026-12-14-release-0-5-25-scaling-readback.md>) and [raw samples](<https://github.com/lmmx/mibz2/tree/908b157b/bench/release-scaling/2026-12-14-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.25>).
- Scratch sizes, the 72% crossing and the count of blocks that fell back (cloud machine; four copies of the 233 blocks): [the original probe](<https://github.com/lmmx/mibz2/blob/908b157b/research/composition-probes/out-tail-packed-tour-inline-flat/README.md>).
- Borrowed against separate scratch, on the i9: [the comparison](<https://github.com/lmmx/mibz2/blob/908b157b/research/composition-probes/pshl-flat-tour-i9/README.md>).
- The later whole-output route: [the deferred tour's code](<https://github.com/lmmx/mibz2/blob/v0.5.33/src/open/out_tail_tour/program.rs>).
