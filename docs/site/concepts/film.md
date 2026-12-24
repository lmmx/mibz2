---
image: assets/film/card.png
description: "A silent seven-minute film of how mibz2 0.5.36 undoes bzip2's sort, with chapters, still pictures and a text account that says everything it shows."
---

# The decoder as a film

bzip2 sorts a text before it packs it, and a decoder has to undo that sort. The ordinary way is a walk that visits every row of the sorted block, and each step has to wait for the one before it. mibz2 first joins whole groups of those steps, all at once, and then makes a much shorter walk that writes a word at every step.

The film shows both walks on one small text, with every state exact, and then what the method does to a real block of 899,931 rows. It ends with the three ways a program can call the decoder, and why their speeds differ. It is silent, and it depicts version 0.5.36. Everything it shows is also told on this page.

<figure class="bf-fig film">
<video id="film" controls playsinline preload="none" width="1920" height="1080" poster="../../assets/film/poster.webp">
<source src="../assets/film/film.mp4" type="video/mp4">
<a href="../assets/film/film.mp4">Download the film (MP4)</a>
</video>
<figcaption>First return: how mibz2 undoes bzip2. Seven minutes, no sound.</figcaption>
</figure>

<!-- film:begin chapters -->
<ol class="film-chapters">
<li><a href="#two-ways" data-film-time="0">0:00 Two ways through a text</a></li>
<li><a href="#arranging" data-film-time="9">0:09 How bzip2 arranges a text</a></li>
<li><a href="#ordinary" data-film-time="65">1:05 The ordinary way back</a></li>
<li><a href="#ribbons" data-film-time="121.5">2:01 Rows that travel together</a></li>
<li><a href="#first-return" data-film-time="147.5">2:27 First return</a></li>
<li><a href="#six-hops" data-film-time="286.4">4:46 Six hops</a></li>
<li><a href="#work" data-film-time="332.4">5:32 Where the work goes</a></li>
<li><a href="#three-ways" data-film-time="362.4">6:02 Three ways to call it</a></li>
</ol>
<!-- film:end chapters -->

## Two ways through a text {#two-ways}

The film opens on the text it will use throughout, `a banana, a banana, a banana!!!!!!`. An ordinary decoder walks through it in 33 steps. mibz2 makes the same journey in six hops, and the rest of the film is about where those six come from.

## How bzip2 arranges a text {#arranging}

![Thirty-three sorted rotations of the text, with the last column marked and the text's own row, number 14, outlined.](../assets/film/arrange.webp)

bzip2 first shortens long repeats: the last two of six exclamation marks become a count. Then it writes out every rotation of the block and sorts them. Rows that begin alike now stand together, and because the letter at the end of a row is the one that comes just before its beginning in the text, neighbouring rows tend to end alike too. The six rows that begin with `n` all end in `a`. Only that last column is kept, with the number of the text's own row, and its runs pack into very few bits.

A decoder reads those bits back one code at a time. A code names a place in a list of letters; the letter is written, and moves to the front of the list. Two further codes are the digits of a count, and repeat the front letter. A real block has up to six tables of codes and may change table after every 50. What comes out is the last column again, not yet the text. ([Huffman decoding](../stages/huffman.md), [move-to-front and runs](../stages/mtf-and-runs.md))

## The ordinary way back {#ordinary}

![Two rows of cells joined by 33 curved lines: each letter of the sorted column above is joined to the same letter in the last column below. A black path follows some of them.](../assets/film/walk.webp)

Sort the letters of the last column and you have the first letter of every row. Equal letters keep their order, so each letter above can be joined to the same letter below. The walk starts at the text's own row, goes down the line to a letter and writes it, goes straight up, and follows the next line. After 33 steps every row has been visited once and the text stands there in reading order.

In memory this diagram is one table, with the next row's number and the row's own letter packed into each entry. The address of each load is inside the answer to the one before, so the steps cannot overlap. lbzip2 makes good use of the time: it expands repeats and updates the checksum inside the walk, and it decodes a block on every thread. mibz2 has [a second answer](couriers.md) for blocks that its shorter walk does not suit, 32 walks through the same table at once.

## Rows that travel together {#ribbons}

![The same diagram with groups of parallel lines drawn as broad ribbons, one for each long run, and six single gold lines for the rows that are kept.](../assets/film/ribbons.webp)

Six equal letters side by side land side by side, in the same order, because equal letters keep their order. One shift moves them all. So every long run of the last column is one ribbon rather than many lines. mibz2 calls a run long from 17 rows on; in the small example it is three. The rows of short runs, and the text's own row, are kept as they are. In the real block 6.7% of the runs are long, and they hold 90% of the rows. ([Pass 1](../stages/pass-1.md))

## First return {#first-return}

![A join: a red frame around the last three rows, a wide ribbon that lands beside them, and stacks of letters under the ribbons that have been joined already.](../assets/film/join.webp)

Read the text from one kept row until the next. What you read is that row's **return word**. Six kept rows, six words, and together they are the whole text. The question is how to find them without making the walk that they are meant to replace.

mibz2 looks at the last rows of the diagram. One ribbon lands on them and another leaves from them, so the two can be joined into one, and those rows are gone. The ribbon now carries both letters, in reading order. In the text, this one join has closed several stops in several places at once. When the two ribbons are not equally wide, the wider one is cut, and the text shows why: of the six places where `an` stands, three follow a `b` and three an `n`. Fourteen joins later no row is left but the six kept ones, and each carries its whole word.

![Six columns with gold plates, numbered 0, 1, 2, 12, 13 and 14, each carrying its return word as a stack of letters.](../assets/film/six.webp)

A join costs the same for one row as for thousands, which is why long runs are joined and short ones kept, and why the method pays on blocks with long runs. Each join leaves every kept row's return unchanged. That is [proved in Lean](../stages/induction.md) for the mathematical model, as `step_eval_wordAt`, and the film shows what it says: open a word again and its letters fall back into the text, each in its own place, with no kept row between them.

In a text that repeats exactly, one ribbon can land just where it began. Nothing leads into it, so it is dropped, and the word that is left is written as often as the text repeats.

The decoder stores no stacks of letters. A join copies both words to the end of a tape, and a word is then only a start and a length. On the real block, 11,215 joins do for 899,931 rows. This map is not free, though. Where it would not pay, as in prose, whose runs are short, mibz2 does not build it and walks the ordinary table instead.

## Six hops {#six-hops}

![Six columns with a path that visits them in turn, and the text above, written word by word.](../assets/film/tour.webp)

Match the letters by which the words arrive with the kept rows, and the picture of the ordinary walk is back, with six columns instead of 33 and a word on every line. ([Wiring](../stages/wiring.md)) Six hops write the text. On the real block there are 89,874 hops. They still depend on one another, so mibz2 divides the tour into 96 parts, and twelve walkers take turns on one thread: while one waits for its answer, the others go on. ([The tour's chase](../stages/chase.md))

![A line of bytes above a line of letters: the count byte at the end of the block turns into two more exclamation marks.](../assets/film/settle.webp)

Writing a short word copies 16 bytes whatever its length, and the next word covers the spare ones. ([Spelling](../stages/spelling.md)) The last word of the example is a count, and the letters that it repeats are the end of the word before, so repeats have to be expanded across the seams between words. Then the checksum of the finished text is compared with the stored one. ([Settle](../stages/settle.md)) Both decoders have produced the same bytes: one by 33 steps that wait for each other, the other by fourteen joins and six hops.

## Where the work goes {#work}

![Bars that show, for the real block, the rows that are kept, the hops and the bytes by kind of word, and one thread's time by stage.](../assets/film/work.webp)

In the real block one row in ten is kept, and the table that has to be walked is ten times smaller. Five hops in six still write a single letter, but one in thirteen writes a long word, and those write 86% of the text. One word of 320 letters is stored once and written 161 times.

A tenth of the steps is not a tenth of the time. On one thread, building the map takes 29% of the cycles and following it 26%; the rest goes on unpacking the codes, expanding repeats and checking the sum, which touch every byte whatever the walk was like. These shares are those of version 0.5.33 on an Intel Core i9-10900K, the last that were measured. ([The stages and their cost](../stages/index.md))

## Three ways to call it {#three-ways}

![Two curves of speed against threads: the stream's goes flat from eight threads on, below the ceiling of its one reader; the in-memory reader's climbs on.](../assets/film/lanes.webp)

The same decoder can be called in three ways, and each leaves something else waiting.

- **`BzReader::parallel`** takes any stream. Nothing in the format says where the next block starts, so one thread reads all the codes in order and hands blocks to workers. From about eight threads the workers wait for it, and the curve goes flat. Version 0.5.36 did not change this reader.
- **`BzReader::parallel_in_memory`** takes the whole compressed file in memory. Every thread can look for a block of its own, nobody reads for the others, and the curve climbs on.
- **`decode_parallel`** returns one contiguous result. All of it is new memory, which the system hands out page by page as it is first touched, where a reader sends the same few buffers round again. Past 1 GiB, version 0.5.35 had to start again on the streaming route, and 0.5.36 does not.

![A table of the five ways to call mibz2, with what each needs, how much memory it takes, when its first bytes come, and what limits it.](../assets/film/guide.webp)

[Which API should I use?](../getting-started/which-api.md) has the same guide in full, with code.

## The words the film uses {#words}

The film has its own plain words for things that these pages and the source call by their technical names.

| in the film | on these pages | in the source |
|---|---|---|
| kept row | retained row | `m` rows, `s < m` |
| long run, ribbon | thick strip | `strips` |
| join | elimination step | `elimination` |
| return word | first-return word | tape descriptor, code |
| neighbouring rows with one word | band | `bands` |
| hop | step of the tour | `links[row]` |
| copying the words | spelling | `spell` |

## Where the figures come from {#evidence}

Every number, letter and line in the film is computed from recorded traces, and nothing was drawn by hand. The small text follows the shipped rule exactly, but mibz2 would not build this map for so small a block; the real block is one that it does build it for. The [evidence ledger](https://github.com/lmmx/mibz2/blob/master/research/explainer-film/EVIDENCE.md) says what was measured, on which version and by which clock, and lists every place where a picture is simpler than the program. The [table of figures](https://github.com/lmmx/mibz2/blob/master/research/explainer-film/FIGURES.md) gives the source of every number on screen, and a test reads the pictures and compares. The [film's source](https://github.com/lmmx/mibz2/tree/master/research/explainer-film) is a Rust crate that nothing in mibz2 depends on.

## Transcript {#transcript}

<!-- film:begin transcript -->
<details markdown>
<summary>What a narrator would say, and the caption on screen</summary>

**Two ways through a text**

| time | narrator | on screen |
|---|---|---|
| 0:00 | Undoing bzip2's sort means walking the text, step by step. | An ordinary decoder walks this text in 33 steps. |
| 0:04 | mibz2's method joins steps first, then makes the journey in six hops. | mibz2's method joins steps first, then makes six hops. |

**How bzip2 arranges a text**

| time | narrator | on screen |
|---|---|---|
| 0:09 | First, bzip2 shortens repeats: six exclamation marks become four, and a count. | First, long repeats: four equal letters, then a count. |
| 0:14 | Then it sorts every rotation of the text like words in a dictionary, without writing them out. | Take every rotation, and sort them. |
| 0:21 | These six begin with n, and all end in a, the letter before. | Rows that begin alike often end in the same letter. |
| 0:26 | It stores only the last column, and the text's own row: fourteen. | Store only the last column, and the number 14. |
| 0:31 | Runs of equal letters are cheap: sixty-six bits. The fourteen goes into the header. | Runs of equal letters pack into 66 bits. |
| 0:36 | Decoding begins with those bits. A table says where each code ends. | To decode, read one code at a time. |
| 0:41 | Most codes name places in a list. The letter is written, and moves to the front. | A code picks a letter from the list. The letter moves to the front. |
| 0:46 | A and B are digits: they count repeats of the front letter. | Codes A and B count repeats of the front letter. |
| 0:51 | The second digit counts double: this B means four. |  |
| 0:55 | A real block has several code tables, and may change every fifty codes. | In a real block, the code table can change every 50 codes. |
| 1:00 | And here is the last column again. It is not the text yet. | This is the last column again, not yet the text. |

**The ordinary way back**

| time | narrator | on screen |
|---|---|---|
| 1:05 | Sorting this column gives every row's first letter. Equal letters keep their order. | Sort these letters. Equal letters keep their order. |
| 1:11 | These three end in b. Their first difference decides their order. | These rows end in b, and are in order. |
| 1:15 | Put the b in front, and the same letters decide: they stay in order. | Put b in front: the same letters still decide. |
| 1:20 | Start at row fourteen, the text's own. Follow its line down to the letter. | Start at row 14. Follow the line down, and write the letter. |
| 1:26 | Above each letter stands the one that follows it in the text. Go straight up, and down the next line. Every step writes one letter. | Straight above stands the next letter of the text. |
| 1:36 | Thirty-three steps visit every row, and write the text in order. | 33 steps write all 33 bytes, in order. |
| 1:40 | In memory, this is a table: the next row's number, packed with this row's letter. | In memory, each row holds the next row's number and a letter. |
| 1:46 | It jumps all over the table, and each load waits for the last. | Each entry names the next row, so every step must wait. |
| 1:51 | bzip2 uses that wait to expand counts and update the checksum; lbzip2, on every thread. | bzip2 works during the wait; the parallel lbzip2, on many blocks. |
| 1:57 | But in each block, every row still gets its own visit. | Still, every row gets a visit of its own. |

**Rows that travel together**

| time | narrator | on screen |
|---|---|---|
| 2:02 | Six n's start side by side, and land side by side. | Six equal letters, side by side, land side by side. |
| 2:06 | One shift moves all six rows: one ribbon, not six lines. | One shift moves them all: 12 places to the left. |
| 2:11 | Long runs become ribbons. Rows of short runs are kept, and the text's own row. | Long runs become ribbons. Rows of short runs are kept. |
| 2:16 | In a real block, about seven per cent of runs hold ninety per cent of the rows. | In a real block, 6.7% of the runs hold 90% of the rows. |
| 2:23 | Can we work out where whole ribbons lead, without walking a single row? | Can whole ribbons be joined, without walking the rows? |

**First return**

| time | narrator | on screen |
|---|---|---|
| 2:27 | Read from a kept row until you return to one: a return word. | Read until you return to a kept row: one return word. |
| 2:32 | But the decoder does not have this text yet. | The decoder does not have this text yet. |
| 2:36 | mibz2 finds all six words without taking this walk. | mibz2 finds all six words without this walk. |
| 2:40 | They will be collected here, one place for each kept row. | Six places open, one for each kept row. |
| 2:45 | The last six rows end in a. The letter above, next in the text, is n. | Six times, a is followed by n. |
| 2:52 | Six a's moved at once. That closed six steps across the text. | One join. Six places in the text. |
| 2:57 | Again: this space is always followed by b. |  |
| 3:02 | Now three rows meet a ribbon of six. Only half of it is theirs, so it is cut. | Three rows meet a ribbon of six. |
| 3:09 | The text gives the reason: three of the an's come after a b, and three after an n. | Three of the six an follow a b, and three follow an n. |
| 3:16 | When the widths agree, both are used up. | Equal widths: nothing is left over. |
| 3:20 | Each block carries its word, and the words grow. |  |
| 3:24 | These three rows are kept, so their steps stay. |  |
| 3:27 | Now the block is wider. Two bananas are followed by a comma, one by an exclamation mark. | Two bananas are followed by a comma, one by an exclamation mark. |
| 3:34 | The rest go the same way. A ribbon is one entry, whatever its width. |  |
| 3:39 | So a long run costs no more than a short one. That is the gain. | What a join costs does not depend on its rows. |
| 3:45 | Fourteen joins make this map: six kept rows, each with its word. | 14 joins make this map: six hops, not 33. |
| 3:50 | Is it really the same walk? Open one word, and put it back into the text. | Open one word, and check it. |
| 3:57 | The original walk took nine steps here, past eight rows not kept. | Nine steps, one word, no kept row between. |
| 4:02 | The other words fill the rest: every letter once, in place. | Every letter is back, once, in its place. |
| 4:06 | This is first-return induction. A model of it is proved in Lean. | This method is called first-return induction. |
| 4:10 | If a text repeats exactly, a ribbon can land where it started. | If a text repeats, a ribbon can end where it began. |
| 4:15 | No walk enters, so it goes. One word stays, written three times. | The loop is dropped. One word stays. |
| 4:20 | In memory, joining two words copies both to the end of a tape. | Joining two words copies both to the end of a tape. |
| 4:25 | A word is then two numbers and a letter. Rows can share it. | Each word is a start, a length and one letter. |
| 4:30 | In a real block, eleven thousand joins leave one step in ten. | Here 11,215 joins turn 899,931 steps into 89,874 hops. |
| 4:35 | A long run takes about three joins, whatever its length. | Joins depend on long runs, not on rows. |
| 4:38 | This map is not free. Where runs are short, as in prose, mibz2 visits every row, in thirty-two places at once. | This map is not free. With short runs, as in prose, mibz2 visits every row instead. |

**Six hops**

| time | narrator | on screen |
|---|---|---|
| 4:46 | Match the letters once more, now for the kept rows alone. | Match the letters once more, now only six. |
| 4:51 | Then the walk is the old one: down, write, straight up, and on. | Then take the same walk, word by word. |
| 4:56 | Six hops, and the text is whole. | Six hops instead of 33 steps. |
| 5:00 | The real block takes almost ninety thousand hops. They still wait, so twelve walkers take turns on one thread. | On the real block, 89,874 hops: twelve walkers take turns on one thread. |
| 5:08 | A short word is copied as sixteen bytes. The next copy covers the spare ones. | A short word takes a 16-byte copy. The next one covers the spare bytes. |
| 5:14 | The last word is a count for the letter before it: two more exclamation marks. | The last word is a count: two more of the letter before it. |
| 5:20 | The finished text's checksum must equal the stored one. It does. | The finished text must have the stored checksum. |
| 5:24 | Both decoders give the same bytes. One waited thirty-three times. The other made fourteen joins, and waited six times. | The same bytes, by another path: 14 joins, then six waits instead of 33. |

**Where the work goes**

| time | narrator | on screen |
|---|---|---|
| 5:32 | In the real block, one row in ten is kept, and the table shrinks. | A real block: of 899,931 rows, 89,874 are kept. |
| 5:38 | Most hops write one letter. One hop in thirteen writes a long word: most of the text. | Most hops write one letter. 7.5% of them write 86% of the text. |
| 5:44 | This long word is stored once, and written a hundred and sixty-one times. | These 320 letters are written 161 times. |
| 5:49 | Building the map cost this thread more than following it and writing the text. | On one thread, building the map cost more than following it. |
| 5:55 | A tenth of the steps is not a tenth of the time: the map must be built, and the rest remains. | Ten times fewer steps is not ten times faster: building the map takes time, and the rest stays. |

**Three ways to call it**

| time | narrator | on screen |
|---|---|---|
| 6:02 | The same decoder has three calls, and each has its own wait. | One decoder, three calls. Each waits for something different. |
| 6:07 | Here one thread reads the codes in order, to find where each block ends. | In this call, one thread finds every block, in order. |
| 6:13 | The workers catch up, and the curve goes flat. This release changed nothing there. | From eight threads on, the workers wait for that one thread. |
| 6:18 | All threads first search the file for the blocks' marks; then each takes its own. | In memory, the threads first find every block; then each takes its own. |
| 6:24 | With few threads, the previous release still read memory as a stream. | With few threads, 0.5.35 still took the stream’s way. |
| 6:28 | One large result needs new memory. The first two calls reuse small buffers. | One large result also needs new memory, page by page. |
| 6:33 | These are sizes, not thread counts: one, four and eight copies of the same file. | ×1, ×4, ×8: one file of Wikidata JSON, once, four and eight times over. |
| 6:39 | Past one gibibyte, the old version started again: three gigabytes a second in all. The new one does six. | Past 1 GiB of result, 0.5.35 had to start again. 0.5.36 does not. |
| 6:47 | A pipe or a file: BzReader parallel. |  |
| 6:50 | A file in memory: parallel in memory. |  |
| 6:53 | One result, in one piece: decode parallel, all at the end. |  |
| 6:57 | One thread: BzReader new. |  |
| 6:59 | If your program pushes the data in: StreamDecoder. |  |
| 7:03 | A return word: the text from one kept row to the next. | A return word is the text from one kept row to the next. |

</details>
<!-- film:end transcript -->
