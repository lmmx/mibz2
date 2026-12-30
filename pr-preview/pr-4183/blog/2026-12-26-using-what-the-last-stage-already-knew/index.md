[mibz2 · Research blog](<https://lmmx.github.io/mibz2/pr-preview/pr-4183/blog/index.md>)

# Decoding faster by using what the last stage already knew

The early stages of a bzip2 decoder kept rediscovering facts that a previous stage had already established, and mibz2 no longer pays for three of them.

26 December 2026 · 9 min read · [Research result](<#5-what-did-the-release-gain>)

Shipped in mibz2 [0.5.38](<https://lmmx.github.io/mibz2/pr-preview/pr-4183/benchmarks/history/#release-0-5-38>) ([changelog](<https://github.com/lmmx/mibz2/blob/master/CHANGELOG.md#0538---2026-12-25>))

A decompressor is usually built as a row of stages, each of which reads what the one before it wrote. That keeps the stages simple. It also means that anything a stage worked out along the way, and did not write down, has to be worked out again by the next.

The most studied part of a bzip2 decoder is the step that undoes its sort. Before that can start, the compressed input has to be read, divided into blocks, turned from codes into symbols, and turned from symbols into the runs of letters that the sort left behind. By December we had made the main step fast enough for this preparation to matter, and three places in it turned out to be doing something twice.

Release 0.5.38 removes all three. On our ten-core workstation, the call that returns a whole 839 MB output went from 136 to 126 ms, or 6.67 GB a second. The three changes help different callers and different files, so each has a section of its own: [a list that was written only to be read back](<#1-why-write-a-list-that-is-read-once>), [a copy of the input that nobody needed](<#2-why-copy-the-input-before-scanning-it>), and [a single symbol that sent a whole block down the slow path](<#3-why-should-one-symbol-slow-a-whole-block>). [Section 4](<#4-what-did-each-experiment-show>) says what each was worth by itself, and [section 5](<#5-what-did-the-release-gain>) what they did together.

## 1\. Why write a list that is read once?

After bzip2 has sorted a block, equal letters sit together in runs, and it stores the runs compactly in a form called move-to-front. The decoder's move-to-front stage turns this back into runs. It finds, say, three `a`s, then one `b`, then twenty `a`s.

The next stage, which we call Pass 1, sorts those runs into two kinds for [our main decoding method](<https://lmmx.github.io/mibz2/pr-preview/pr-4183/blog/2026-11-19-open-returns/index.md>). A run of at most 16 rows is short, and its rows are put in a queue belonging to their letter. A longer run is noted once, as a whole.

Until now the two stages communicated through a list. The first wrote a two-byte record for every run, holding a letter and a length. The second read each record back, compared the length with 16, and put it in the right place.

Where the runs go

Conceptual, for three runs. Rows are counted along the short runs only, since those are the ones that are kept.

At the moment it writes a record, the first stage already knows everything that the second will need: the letter, the length, and how many rows have gone by. The list even loses something. One byte cannot hold a length above 127, so a longer run was cut into several records, and Pass 1 had to recognise the pieces and put them back together.

So the move-to-front stage now fills the queues itself, and there is no list and no Pass 1. Moving the work is not the same as removing it, though, and it was fair to doubt whether the first stage would simply become slower by the same amount. We counted processor cycles on a virtual machine, for the 210 MB Wikidata file and two workers.

| Stage | Before (million cycles) | After |
| --- | ---: | ---: |
| Move-to-front | 69.0 | 96.2 |
| Pass 1 | 70.8 | 0.5 |
| Preparing the long runs | 31.7 | 20.7 |

Pass 1 had cost 71 million cycles, and its useful work cost 27 million once it was done in the first stage. The rest had gone on writing the list, reading it, and deciding a second time what kind of run each record described. The half million that remains comes from a few blocks that still go the old way.

Two earlier versions show that this was not obvious. In one, the queues were given fixed addresses, so that they never had to be extended. That looked like the wasteful part, and removing it gained nothing. In the other, the first stage picked out the long runs and left the short ones to Pass 1. Pass 1 then took half as long, but the first stage gave most of that back. What remained of Pass 1 only copied records into queues, and that suggested not writing the records.

The stage has to be sure that a block suits the main method before it starts, because it no longer produces the list that the other methods read. It declines a block that has too many short runs, and the block is then prepared as before. This change applies to the call that returns the whole output, on a processor with AVX2 instructions, when it has at least eight cores and at least as many threads as cores.

## 2\. Why copy the input before scanning it?

A bzip2 file has no index, and a block does not say how long it is. Its end is known only once all of its codes have been read. In mibz2's streaming reader one thread therefore reads the codes of every block in order, and hands the blocks to the other threads to be decoded. We call it the scanner.

The input arrives in pieces of 4 MiB. The scanner used to copy each piece onto the end of a window of its own and read it there. The reason was the joins: a block may begin in one piece and end in the next, and in a single window that needs no special treatment.

Scanning the input where it arrived

Conceptual, and not to scale: the bytes copied at a join are a small part of a 4 MiB piece.

But the bytes had been put in memory by the read, and only those near a join have to be next to bytes from another piece. Now each piece is scanned where it is. Only a stretch on either side of a boundary is copied, so that a block that crosses it can be read in one go.

The scanner also used to insist on having 2 MiB of input ahead of it. Compressed blocks are much smaller than that in Wikidata, and it has just seen how large the recent ones were. It now asks for a quarter more than the largest of those, within fixed limits.

We had tried the main idea in November, and turned it down. The copying was real, but the threads decoding the blocks were slower than the scanner, which spent the time it saved waiting for them. Since then the decoding has become fast enough that, with ten threads, the scanner sets the pace. The same saving now shortens the whole run. A rejected optimisation is worth keeping with the reason for its rejection, because the reason can expire.

## 3\. Why should one symbol slow a whole block?

The move-to-front stage is fast because it handles many symbols at a time with the processor's vector instructions, and it can do that because each symbol fits in one byte. There is one that does not. A byte has 256 possible values. In a block that uses all of them, the symbols run up to 256, which is one more than a byte can hold.

Few blocks of text use every value. Executables and shared libraries nearly always do. In those blocks the previous stage, which decodes the symbols, stored 255 in place of 256, and kept a separate list of the positions where it had done so.

The move-to-front stage asked that list one question: is it empty? If not, the whole block went to a slow loop that takes one symbol at a time. In the binaries we looked at, a block had between 18 and about 3,300 of these symbols among more than 100,000. The slow loop took 8 to 10 ms of a block's 15.

The list knows more than whether it is empty. It says where the exceptions are. So the fast loop now runs on every such block, and only when it meets a 255, which could be one or the other, does it look at the list to see which. The rest of the block goes at full speed. In the same change, short pieces of text are written at a fixed width of 32 bytes instead of their exact length, which spares the processor a decision for each one.

## 4\. What did each experiment show?

Each change was tested alone, against the version of mibz2 it was to be added to, on the same i9-10900K. The three experiments timed different things. For the list it was a whole program that returns all of its output, for the copy it was the streaming reader, and for the blocks that use all 256 values it was the whole-output call alone. The groups below should therefore not be compared with one another.

| Change | Input, threads | Time ratio (95% interval) |
| --- | --- | ---: |
| **No list** | Wikidata, 839 MB, 10 | 0.961 (0.949–0.973) |
|  | 2.67 GB of different blocks, 10 | 0.953 (0.948–0.959) |
|  | Wikidata in 100 kB blocks, 10 | 0.802 (0.784–0.821) |
| **No copy** | Wikidata, 839 MB, 4 | 0.973 (0.963–0.983) |
|  | the same, 10 | 0.945 (0.942–0.948) |
|  | the same, 16 | 0.926 (0.907–0.946) |
| **All 256 values** | an executable, 10 | 0.829 (0.817–0.842) |
|  | a shared library, 10 | 0.872 (0.856–0.889) |
|  | Wikidata, 839 MB, 10 | 1.001 (0.992–1.009) |

The clock matters. The first group includes reading the file, checking the result and freeing the memory, none of which the change can affect. The same runs also recorded the call by itself, and on that clock the 839 MB file has a ratio of 0.925 (0.915–0.935). It is nearly the same saving, about 10 ms, as a share of a shorter time.

The third group does what its mechanism predicts and nothing else. Wikidata's text never uses all 256 values, and its time does not move. At four threads the same executable and library took 0.777 and 0.715 of the time.

**The costs were small, and they are not all explained.**

- Without the list, peak memory rises by up to 4% on files with small blocks. Random data and ordinary text show no resolved change, though for text at 20 threads the interval reaches as far as 8% slower. In a second build of the same code, laid out differently in memory, a file of binary records was 2.6% slower (0.5–4.9%).
- Without the copy, text at two threads first came out 9.6% slower (1.3–18.6%) in 16 rounds, and the change was refused by a rule we had fixed beforehand. The one repeat that our rules allow ran for 640 rounds and gave a ratio of 1.0015 (0.988–1.016). Both results stand in the record.
- Without the copy, two files were slower with four threads on our automatic benchmark's machines. A repeated pattern lost 5.4% in one run (1.3–9.7%), and random data lost 4.5% (1.2–7.9%). The workstation showed no loss on random data. It has not been given the pattern.

## 5\. What did the release gain?

None of those experiments had all three changes in it. What they do together is measured by comparing the published releases, 0.5.38 with 0.5.37.

| Call and input | Threads | Time ratio (95% interval) |
| --- | ---: | ---: |
| Whole-output call, 839 MB | 10 | 0.917 (0.903–0.932) |
|  | 20 | 0.922 (0.912–0.932) |
| Whole-output call, 210 MB | 10 | 0.935 (0.917–0.953) |
| Streaming reader, 210 MB | 4 | 0.982 (0.951–1.014) |
|  | 8 | 0.967 (0.952–0.983) |
|  | 10 | 0.957 (0.953–0.962) |
|  | 12 | 1.009 (0.924–1.103) |
|  | 16 | 0.929 (0.893–0.968) |
|  | 20 | 0.914 (0.876–0.954) |

The whole-output call gained about what the first change had promised on the same clock, 0.917 beside 0.925. That is reassuring, but the two come from separate runs and the intervals overlap, so the small difference says nothing about the other changes.

The streaming reader's ratio at ten threads is likewise close to what the second experiment gave for the same file, 0.957 beside 0.956. At 16 and 20 threads some of it is luck. A few of the older version's runs caught the processor at a lower clock speed, and without them the ratios are 0.945 and 0.936. At 12 threads the result is unresolved. Four of the new version's ten runs were slow, for a reason we do not know, although the experiment had found a clear gain there.

It would be wrong to multiply the ratios of section 4 into a larger claim. The first change applies to one call and the second to the other, so on Wikidata no single call receives both. The third does nothing for Wikidata, and the release comparison contains no executables, so its gain rests on its own experiment.

## 6\. What is still done twice?

The first change is in only one of mibz2's ways of decoding. The streaming reader still writes the list and reads it back. A version that brings the same saving there has been tested and merged for a later release. It is not in 0.5.38, and nothing in this post measures it.

*Update (27 December 2026).* That version is in [mibz2 0.5.39](<https://github.com/lmmx/mibz2/releases/tag/v0.5.39>). On the same workstation with one CPU a core, the streaming reader takes 0.935, 0.951 and 0.949 of 0.5.38's time on one Wikidata copy at one, two and four threads. At eight and ten threads its time is unchanged, because the one thread that reads the codes sets the pace.

All three were found with the same question, asked at each boundary between stages: what did the last one know when it finished, and what does the next one do first? A profile will not answer it. Each stage here looked busy and efficient by itself, and Pass 1 in particular had been tuned since November. The waste was visible only by reading two stages together, and noticing that the first line of one was undoing the last line of the other.

---

**Sources:**

- The list of runs: [design, cycle counts and the two earlier versions](<https://github.com/lmmx/mibz2/blob/29ce1ebc8/docs/journal/2026-12-23-front-writes-the-first-pass.md>), and [the experiment](<https://github.com/lmmx/mibz2/blob/29ce1ebc8/frontier/deltas/2026-12-25-front-ranks-adopt-readback.md>). The ratio for the call alone is computed from that run's raw samples, by the same method. The build tested was a little earlier than [the one merged](<https://github.com/lmmx/mibz2/blob/29ce1ebc8/frontier/deltas/2026-12-25-front-ranks-landed.md>).
- The copy of the input: [the experiment and its refusal](<https://github.com/lmmx/mibz2/blob/29ce1ebc8/frontier/deltas/2026-12-25-scanner-input-window-i9-readback.md>), [the repeat on text](<https://github.com/lmmx/mibz2/blob/29ce1ebc8/frontier/deltas/2026-12-25-scanner-input-window-text-i9-readback.md>), and [what was accepted](<https://github.com/lmmx/mibz2/blob/29ce1ebc8/frontier/deltas/2026-12-25-scanner-input-window-landed.md>).
- Blocks with every byte value: [design and counts](<https://github.com/lmmx/mibz2/blob/29ce1ebc8/frontier/deltas/2026-12-24-wide-symbol-front.md>) and [the experiment](<https://github.com/lmmx/mibz2/blob/29ce1ebc8/frontier/deltas/2026-12-25-wide-symbol-front-i9-readback.md>).
- The release comparison: [0.5.38 readback](<https://github.com/lmmx/mibz2/blob/29ce1ebc8/frontier/deltas/2026-12-26-release-0-5-38-history-readback.md>).
- The changes: [\#3940](<https://github.com/lmmx/mibz2/pull/3940>), [\#4025](<https://github.com/lmmx/mibz2/pull/4025>) and [\#3992](<https://github.com/lmmx/mibz2/pull/3992>). The stages as they are now: [move-to-front](<https://lmmx.github.io/mibz2/pr-preview/pr-4183/stages/mtf-and-runs/index.md>) and [Pass 1](<https://lmmx.github.io/mibz2/pr-preview/pr-4183/stages/pass-1/index.md>).
