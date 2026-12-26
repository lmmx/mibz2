---
image: assets/film/card.png
description: "A narrated twenty-minute film of how mibz2 undoes bzip2's sort, in 17 short chapters, with still pictures, subtitles and an account in words."
---

# The decoder as a film

bzip2 puts the letters of a text in a different order before it packs them, and a decoder has to undo that. The ordinary way is a walk that visits every row of the sorted block, and each step has to wait for the one before it. mibz2 first joins many of those steps, a whole group at a time, and then makes a much shorter walk that can write several letters at every hop.

The film works through this on one small text, then shows what the method does to a real block of 899,931 rows, and ends with the three ways a program can call the decoder. It assumes no knowledge of bzip2. This page tells the same story in words, with the details that the film leaves out.

<figure class="bf-fig film">
<video id="film" controls playsinline preload="none" width="1920" height="1080" poster="../../assets/film/poster.webp">
<source src="../assets/film/film.mp4" type="video/mp4">
<track kind="captions" src="../assets/film/narration.vtt" srclang="en" label="English">
<a href="../assets/film/film.mp4">Download the film (MP4)</a>
</video>
<figcaption>How mibz2 undoes bzip2. Narrated, 20 minutes 47 seconds, with English subtitles.</figcaption>
</figure>

Choose a chapter to play the film from there.

<!-- film:begin chapters -->
<ol class="film-chapters">
<li><a href="#the-promise" data-film-time="0">0:00 The promise</a></li>
<li><a href="#sorting" data-film-time="54.2">0:54 Sorting the rotations</a></li>
<li><a href="#packing" data-film-time="147.167">2:27 Packing the last column</a></li>
<li><a href="#what-comes-next" data-film-time="221.633">3:41 What comes next?</a></li>
<li><a href="#finding-the-letter" data-film-time="298.6">4:58 Finding the right letter</a></li>
<li><a href="#why-its-slow" data-film-time="393.467">6:33 Why it’s slow</a></li>
<li><a href="#ribbons" data-film-time="448.033">7:28 Rows that travel together</a></li>
<li><a href="#kept-rows" data-film-time="510.667">8:30 Which rows do we keep?</a></li>
<li><a href="#first-return" data-film-time="607.667">10:07 The first return</a></li>
<li><a href="#joining" data-film-time="682.533">11:22 Joining two ribbons</a></li>
<li><a href="#entries" data-film-time="775.9">12:55 What goes in each entry?</a></li>
<li><a href="#six-hops" data-film-time="846.367">14:06 Six hops</a></li>
<li><a href="#wikidata" data-film-time="893.6">14:53 A block from Wikidata</a></li>
<li><a href="#work" data-film-time="986.733">16:26 Where does the time go?</a></li>
<li><a href="#three-ways" data-film-time="1065.47">17:45 Three ways to call it</a></li>
<li><a href="#choosing" data-film-time="1166.53">19:26 Choosing a call</a></li>
<li><a href="#fewer-steps" data-film-time="1218.47">20:18 Fewer steps</a></li>
</ol>
<!-- film:end chapters -->

## The promise {#the-promise}

The film uses one text nearly all the way through: `a banana, a banana, a banana!!!!!!`. An ordinary decoder needs 33 steps to put its letters back in order, each waiting for the one before. mibz2 joins steps before it sets off, and then crosses the same text in six hops.

## Sorting the rotations {#sorting}

![The 33 sorted rotations of the block as a square of small letters. The last six rows are lit and framed at both ends: they begin with n and end in a. A grey 14 stands beside the text's own row. In the text above, an a is marked just before an n.](../assets/film/rotations.webp)

bzip2 first shortens long repeats: it keeps four of the six exclamation marks and writes a count for the other two. Then it sorts every rotation of the block. The letter at the end of a rotation is the one that comes just before its beginning, so rows that begin alike often end alike too: the six rows that begin with `n` all end in `a`. That is the Burrows-Wheeler transform. bzip2 stores only the last column and the number of the text's own row, 14, and never writes out the square.

## Packing the last column {#packing}

The last column is packed as places in a list of letters. A letter that has just been used moves to the front of the list, so letters that keep coming back get small numbers, and a run of equal letters needs only a count. Those numbers are then stored as codes of different lengths, 66 bits in all for this column. A real block has two to six tables of codes and may change table after every 50. ([Huffman decoding](../stages/huffman.md), [move-to-front and runs](../stages/mtf-and-runs.md))

## What comes next? {#what-comes-next}

![Only the first and last columns of the square are left. An a is framed in the first column, and twelve a's in the last, with the question: 12 of them, which one is ours?](../assets/film/next-letter.webp)

Take the first letter off the front of a rotation and put it at the back, and the next letter of the text is at the front. That new rotation is somewhere in the square as well. So the way to read on is to find the row that has our letter at its back, and look at the front of the same row. The decoder has only the last column, and can sort it to get the first. In the last column there are twelve `a`s, and it has to know which of them it has just read.

## Finding the right letter {#finding-the-letter}

![Two rows of cells joined by 33 lines: each letter of the sorted column above is joined to the same letter in the last column below. A dot stands at row 14, and the whole text has been written along the top.](../assets/film/walk.webp)

The twelve rows that start with `a` are sorted by what follows the `a`. Put the `a` at the back of each, and what followed it still decides the order. So equal letters stand in the same order in both columns, and the third `a` of the first column is the third `a` of the last. With that, each letter above can be joined to the very same letter below. To read the text, start at row 14, follow the line down, write the letter, go straight up, and follow the next line.

## Why it’s slow {#why-its-slow}

In memory this diagram is one list with an entry for every row, which holds the letter and the number of the row to visit next. For the real block it takes 3.6 MB. The address of each visit is inside the answer to the one before, so the steps of one walk cannot overlap, and a wait is about 60 cycles, by a probe of random reads over 4 MiB on an Intel Core i9-10900K.

Other decoders make good use of the wait. bzip2 expands repeats and updates the checksum inside the walk, and lbzip2 does the same with a block on every thread. mibz2 has [a second answer](couriers.md) for blocks that its shorter walk does not suit, which visits every row too, but in 32 places at once.

## Rows that travel together {#ribbons}

Six `n`s that stand side by side in the last column stand side by side in the first column too, and in the same order. Their six lines can be drawn as one ribbon. It does not work the other way round: the twelve `a`s are all together above, but below they stand as three, three and six, so they need three ribbons. Making a ribbon is work, so it has to be wide enough to repay that. In the small example three letters are enough; in a real file mibz2 asks for 17. ([Pass 1](../stages/pass-1.md))

## Which rows do we keep? {#kept-rows}

![The same diagram with groups of parallel lines drawn as broad ribbons. Rows 0, 1, 2, 12, 13 and 14 are gold; row 14 is marked as the start, and the letter at the bottom of it as the count.](../assets/film/ribbons.webp)

Where a ribbon comes into a row, the decoder can work out the way through that row in advance and never stop there. Where the letter at the bottom of a row stands alone or in a pair, a join would cost about as much and help hardly any paths, so that row keeps an entry of its own. So does the text's own row, whatever is at the bottom of it. These are the **kept rows**, and in the small example there are six.

## The first return {#first-return}

![Two entries of the shorter list. Row 14: visit row 2 next, and write a banana with its comma. Row 2: visit row 13 next, and write a space. Above, the same letters are marked in the text.](../assets/film/first-return.webp)

Follow the ordinary walk from one kept row until it reaches a kept row again. What it has written on the way is the **first-return word** of the row it left. From row 14 that is nine letters, and the walk arrives at row 2. From row 2 it is a single space. Put the word and the arrival row in one entry, and one hop does what nine steps did. The question is how to fill in those entries without making the walk that they are meant to replace.

## Joining two ribbons {#joining}

![A join: a red frame around the last six rows, where the ribbon that arrives with the letter a meets the ribbon that leaves with the letter n. Six paths run through both.](../assets/film/join.webp)

mibz2 looks at the last rows of the diagram. One ribbon arrives there with six `a`s, and another leaves with six `n`s. No kept row is among them, so the two can be joined into one ribbon that writes both letters, in reading order. One join has made six shortcuts, in six places of the text. When the ribbons are not equally wide, the wider one is split, and what is left over waits for a later join.

## What goes in each entry? {#entries}

![Six columns with gold plates, numbered 0, 1, 2, 12, 13 and 14, each carrying its word as a stack of letters.](../assets/film/six.webp)

Each join keeps the letters of both paths, in the order in which the ordinary walk would have written them. After fourteen joins only the six kept rows are left, and each has its whole word. This is **first-return induction**. Each join leaves every kept row's word and arrival row unchanged, which is [proved in Lean](../stages/induction.md) for the mathematical model as `step_represents`. The proof is about the method and not about every line of the decoder.

What a join costs does not depend on how many rows it takes, which is why long runs are joined and short ones kept. The film draws words as stacks of letters, but the decoder stores none. Joining two words copies both to the end of a tape, once for all the rows of the join, and a word is then only a start, a length and one letter more. In a text that repeats exactly, one ribbon can land just where it began. Nothing leads into it, so it is dropped, and the word that is left is written as often as the text repeats.

## Six hops {#six-hops}

![Six columns, each with the word that arrives there as a stack of letters. A black path has made two hops, and above it the first ten letters of the text are written.](../assets/film/tour.webp)

Match the letters by which the words arrive with the kept rows, and the picture of the ordinary walk is back, with six rows instead of 33 and a word on every line. ([Wiring](../stages/wiring.md)) Six hops write the text. A short word takes a copy of 16 bytes whatever its length, and the next word covers the spare ones. ([Spelling](../stages/spelling.md))

![The finished text as a line of 34 letters. A red frame holds its last six, all exclamation marks, numbered 1 to 6: the last two stand where the count was.](../assets/film/count.webp)

The last word is the count from the beginning: two more of the letter before it. That letter is the end of the word before, so repeats have to be expanded across the seams between words. Then the checksum of the finished text is compared with the stored one. ([Settle](../stages/settle.md)) The ordinary walk and the shorter one give the same bytes, one by 33 steps that wait for each other, the other by fourteen joins and then six hops.

## A block from Wikidata {#wikidata}

In the real block 6.7% of the 51,184 runs are 17 letters or longer, and they hold 90% of the rows. So one row in ten is kept, and 11,215 joins turn 899,931 steps into 89,874 hops, about three joins for each long run. The list that has to be walked shrinks from 3.6 MB to 0.36. Five hops in six still write a single letter, but one in thirteen writes a word of 17 letters or more, and those write 86% of the text.

The hops of one walk still depend on one another. But a walk can start at any kept row, so mibz2 starts at 96 of them, and twelve walkers take turns on one thread: while one waits for its answer, the others go on. In the end the 96 parts are put in the text's order. ([The tour's chase](../stages/chase.md) describes an earlier version of this, with eight walkers.)

## Where does the time go? {#work}

![One thread's time as a bar in parts: unpack 21%, prepare and join 29%, hop and write 26%, expand and check 20%, and a little for the rest.](../assets/film/work.webp)

A tenth of the steps is not a tenth of the time. In version 0.5.33, the last with published shares, preparing the shortcuts took 29% of one thread's cycles, and following them and writing the words 26%. The rest goes on unpacking the codes, expanding repeats and checking the sum, and is the same whatever the walk was like. ([The stages and their cost](../stages/index.md)) When mibz2 first used the method, in version 0.5.7, it decoded Wikidata 7 to 11% faster than 0.5.6 on eight threads or more.

Because the preparation is not free, mibz2 counts a block's runs before it begins. Up to 10 runs for every 100 rows it goes ahead, and up to 21 if few enough rows would be kept; the real block has 6.3. Prose has about 14, but they are so short that two rows in five would be kept. Such a block is walked row by row, in 32 places at once, and so is one with fewer than 1.6 runs for every 100 rows, as a safeguard.

## Three ways to call it {#three-ways}

![Ten lanes, one for each thread, filled with blocks and without a gap. Beside them two curves of speed against threads: the stream's goes flat from eight threads on; the in-memory reader's climbs on to ten.](../assets/film/lanes.webp)

The same decoder can be called in three ways, and each leaves something else waiting. The speeds here are for version 0.5.36 and Wikidata JSON on a ten-core i9-10900K. It packs about 18 to 1, and prose is several times slower.

- **`BzReader::parallel`** takes any stream. A block does not say how long it is: its end is known only when its codes have been read. So this reader reads all the codes in order, on one thread, and hands the blocks to workers. (lbzip2 lets every thread search the stream for the marks that begin the blocks.) With four threads there are too few workers; from about eight they wait for the one that reads, and the curve goes flat at 5.7 GB/s, just below the 5.8 that one thread can read. Version 0.5.36 changed nothing in this reader. Version 0.5.37 has since made it much faster with two or three threads: one Wikidata copy takes 0.58 of the time at two. Version 0.5.38 reads the compressed bytes where they arrive instead of copying them first, which lifts the flat part to 6.0 GB/s at ten threads.
- **`BzReader::parallel_in_memory`** takes the whole compressed file in memory. Every block begins with the same 48-bit mark, so the threads first search the file for those marks together, and then each reads and decodes blocks of its own. The curve goes on to 7.8 GB/s, with all ten cores busy. With one to three threads version 0.5.35 still read memory like a stream, and 0.5.36 is 1.7 to 1.9 times as fast there.

## Choosing a call {#choosing}

The third call, **`decode_parallel`**, returns one contiguous result. All of it is new memory, which the system hands out page by page as it is first touched: 204,786 pages for four copies of the file, where a reader sends the same few buffers round again. Past 1 GiB of result, version 0.5.35 had to start again as a stream and gave 3.0 GB/s for eight copies of the file; 0.5.36 does not, and gives 6.3. One and four copies, at 5.4 and 6.1 GB/s, are as before. (Version 0.5.38 brings those two to 5.8 and 6.7.) These four speeds time the call alone, so they do not belong beside the two curves.

| | `BzReader::parallel` | `BzReader::parallel_in_memory` | `decode_parallel` |
|---|---|---|---|
| **you have** | a pipe, a socket or a file | a whole `.bz2`, read or mapped to memory | the whole `.bz2`, and room for the result |
| **memory** | a few blocks per thread | a few blocks per thread | the whole result |
| **first bytes** | after 4 MiB of input, or at its end | after a search for block marks | when all is done |
| **limited by** | one thread, in order | your cores | cores and new memory |
| **in Python** | `mibz2.open` | Rust only | `mibz2.decompress` |

For one thread there are `BzReader::new` and `decode`, and for data that your program pushes in there is `StreamDecoder`, whose `next_block` lends you each block.

Only on x86-64 Linux, as a rule with eight or more cores, do the second and third call search for the marks; elsewhere they read in order, like the first. [Which API should I use?](../getting-started/which-api.md) compares the calls at more length. Its speeds time the whole program, so they are lower than the film's. The [quickstart](../getting-started/quickstart.md) has code.

## Fewer steps {#fewer-steps}

The first nine letters of the small text took nine steps, and one hop writes all nine and arrives at the same place. That is what mibz2 gains where long runs let it join many paths at once: every byte comes back, with fewer trips to memory to find out what comes next.

## The words the film uses {#words}

The film has its own plain words for things that these pages and the source call by their technical names.

| in the film | on these pages | in the source |
|---|---|---|
| step | step of the walk | `tt[i]` |
| kept row, gold row | retained row | `retained`, `m` of them |
| ribbon | thick strip | `Strip` |
| join | elimination step | the elimination in `endpoint.rs` |
| first-return word | return word | a code of two bytes |
| the shorter list | compressed permutation | `OpenCells` |
| hop | hop | `links` |
| writing the words | spelling | `spell` |

## Where the figures come from {#evidence}

The letters, rows, words, counts and speeds in the film come from recorded runs. The pictures of waiting, of copying and of threads at work are schematic or simulated, with the measured proportions where there are any. The small text is worked by the shipped method with one number changed: a run counts as long from 3 rows instead of 17. mibz2 itself would not build this map for it, because its runs are too short: it has 33 for every 100 rows, and the map ends at 21. The real block is one that it does build it for.

The [evidence ledger](https://github.com/lmmx/mibz2/blob/master/research/explainer-film/EVIDENCE.md) says what was measured, on which version and by which clock, and lists every place where a picture is simpler than the program. The [table of figures](https://github.com/lmmx/mibz2/blob/master/research/explainer-film/FIGURES.md) gives the source of every number on screen, and a test reads the pictures and compares. The [film's source](https://github.com/lmmx/mibz2/tree/master/research/explainer-film) is a Rust crate that nothing in mibz2 depends on.

## Transcript {#transcript}

<!-- film:begin transcript -->
<details markdown>
<summary>What the narrator says</summary>

**The promise**

| time | narrator |
|---|---|
| 0:00 | When bzip2 compresses a file, it puts the letters in a different order, so that equal letters end up side by side, where they pack into very little space. |
| 0:12 | To get the file back, a decoder has to undo that shuffle. |
| 0:16 | The ordinary way is to follow a trail from one letter to the next, and only when you have found one letter do you learn where the next one is. |
| 0:25 | For this little text, that takes thirty-three steps, each waiting for the one before. |
| 0:33 | mibz2 is a faster decoder. |
| 0:35 | It finds steps that always go the same way, and joins them together before it sets off. |
| 0:40 | Then six hops are enough for the same text. |
| 0:45 | We'll see how that is possible, which files it helps with, and which of mibz2's calls suits your own program. |

**Sorting the rotations**

| time | narrator |
|---|---|
| 0:57 | bzip2 cuts a large file into blocks, and packs each block separately. |
| 1:02 | This little text is a block of its own, and we'll use it all the way through. |
| 1:07 | bzip2 begins by shortening long repeats. |
| 1:10 | It keeps four of these six exclamation marks, and then writes a count to say that there are two more. |
| 1:16 | We'll meet that count again at the very end. |
| 1:19 | Next, picture a square table. |
| 1:21 | The first row is the text itself. |
| 1:24 | For the second row, take the first letter off the front and put it at the back. |
| 1:29 | Go on like this until every letter has had its turn at the front. |
| 1:33 | These rows are called rotations. |
| 1:36 | Then bzip2 sorts the rows, like words in a dictionary. |
| 1:41 | The rows are numbered from zero, and our original text has ended up as row number fourteen. |
| 1:47 | Now look at the six rows that start with N. |
| 1:50 | In a rotation, the letter at the back is the one that came just before the front, and in the word banana, there is an A before every N. |
| 2:00 | So all six rows end in A, and in the last column, those six A's stand side by side. |
| 2:09 | That is why bzip2 sorts the rows. |
| 2:12 | It collects equal letters in the last column, and this is called the Burrows-Wheeler transform. |
| 2:19 | bzip2 needs only the last column and the row number fourteen, so it never writes out the whole table. |

**Packing the last column**

| time | narrator |
|---|---|
| 2:29 | The last column is easy to pack, because the same few letters keep coming back. |
| 2:35 | bzip2 keeps a list of the letters in use, and it stores each letter's place in that list. |
| 2:41 | Whenever a letter is used, it moves to the front, so a letter that was used a moment ago has a small number. |
| 2:48 | The decoder keeps the same list, so it can turn the numbers back into letters. |
| 2:53 | Counting from zero, the first number is two, and in place two there is an exclamation mark. |
| 2:59 | So the decoder writes an exclamation mark at the start of the last column, and moves it to the front of the list. |
| 3:07 | The next number is three. |
| 3:09 | Look at the punctuation mark in place three. |
| 3:12 | Where will it go once we've written it? |
| 3:16 | Straight to the front. |
| 3:18 | So if we need the same mark again, we already know where to find it. |
| 3:22 | When a letter repeats, bzip2 only stores how many more of it there are. |
| 3:27 | So a run of six N's takes up hardly any space. |
| 3:31 | At the end, the decoder has the whole last column again. |
| 3:36 | All the right letters are there, but not in the order of the text. |

**What comes next?**

| time | narrator |
|---|---|
| 3:43 | How can the decoder get the text back? |
| 3:46 | It knows that the text is row fourteen. |
| 3:49 | Let's cheat for a moment, and look at the whole table. |
| 3:53 | Row fourteen starts with an A, so the first letter of the text is an A. |
| 3:58 | What comes next? |
| 4:00 | Take that first letter, and put it at the back, as we did before. |
| 4:05 | Now the second letter of the text is at the front. |
| 4:08 | We have seen this rotation already, because every rotation is somewhere in the table. |
| 4:13 | This one is row five. |
| 4:16 | It ends in the A that we have just read, and it starts with a space. |
| 4:20 | So the second letter of the text is a space. |
| 4:26 | That is the whole trick. |
| 4:28 | Find the row where our letter is at the back, and the next letter of the text is at the front of that same row. |
| 4:35 | But the decoder doesn't have the whole table. |
| 4:38 | It has only the last column. |
| 4:40 | It can work out the first column, because the first column has the same letters in sorted order. |
| 4:47 | Everything in between is gone. |
| 4:49 | And in the last column, there are twelve A's. |
| 4:53 | Which of them is ours? |

**Finding the right letter**

| time | narrator |
|---|---|
| 5:00 | Look at the twelve rows that start with A. |
| 5:04 | They all have the same first letter, so it is the rest of the row that decides their order. |
| 5:09 | Now move the A of each row to the back. |
| 5:12 | The rest of the row comes to the front, and it still decides the order. |
| 5:16 | So these twelve A's stand in the same order in both columns. |
| 5:21 | Row fourteen is the third row that starts with A. |
| 5:25 | So our A is the third A in the last column, and that one is at the end of row five. |
| 5:31 | We have found the right row without seeing the middle of the table. |
| 5:37 | Now try the next one yourself. |
| 5:39 | Row five starts with a space, and it is the fifth row that does. |
| 5:44 | So which space in the last column is ours? |
| 5:51 | It is the fifth one, at the end of row twenty-six. |
| 5:54 | And row twenty-six starts with a B, so our text goes on with a B. |
| 6:01 | Let's turn the table on its side, so that the first column runs along the top and the last column along the bottom, with every row standing upright. |
| 6:12 | Now we can draw a line from each letter at the top to that very same letter at the bottom. |
| 6:17 | To read the text, follow a line down, write the letter, and go straight up to the next one. |
| 6:24 | After thirty-three steps, every letter is back in its place. |

**Why it’s slow**

| time | narrator |
|---|---|
| 6:35 | In memory, all these lines are kept in one long list, with an entry for every row. |
| 6:41 | The entry for row five holds the letter at its end, which is our A, and the number twenty-six, because that is the row to visit next. |
| 6:51 | In a large file, one block can have nine hundred thousand rows. |
| 6:56 | A list of that size doesn't fit into the fastest memory of a processor, and the trail jumps all over it. |
| 7:03 | On our desktop computer, one jump took about sixty clock cycles. |
| 7:07 | A processor can often hide a delay like that by starting the next piece of work early. |
| 7:13 | But here, the number of the next row is inside the entry that the processor is still waiting for. |
| 7:19 | So a single walk can't start its next step early. |
| 7:23 | What we can do is give it fewer steps. |

**Rows that travel together**

| time | narrator |
|---|---|
| 7:30 | Look along the bottom of the diagram. |
| 7:33 | This is the last column of our sorted table. |
| 7:36 | Can you find six N's standing side by side? |
| 7:42 | Follow their lines back up to the top. |
| 7:44 | The six N's are neighbours there too, and they're in the same order. |
| 7:48 | We can draw all six lines together as one ribbon. |
| 7:52 | Now try the letter A. |
| 7:54 | All twelve A's sit together at the top. |
| 7:57 | Where do their lines land? |
| 8:01 | At the bottom, we have three A's together, then another three, and finally six. |
| 8:06 | So we'll need three ribbons. |
| 8:08 | It takes work to make a ribbon. |
| 8:11 | We want enough lines in each one to make that work worthwhile. |
| 8:15 | For our little example, we'll make a ribbon whenever we find three or more matching characters together along the bottom. |
| 8:22 | Six lines are still on their own. |
| 8:25 | What happens to the rows where those lines land? |

**Which rows do we keep?**

| time | narrator |
|---|---|
| 8:32 | Remember the list in memory? |
| 8:35 | At the moment, there's an entry for every row. |
| 8:38 | Each entry holds one letter, and the number of the row to visit next. |
| 8:43 | What would a shorter list look like? |
| 8:46 | Let's try a shortcut, starting at row fourteen. |
| 8:49 | Suppose we put the first nine characters together in one entry. |
| 8:53 | That takes us all the way to row two. |
| 8:56 | We'd still look up row fourteen to begin the hop. |
| 8:59 | Then we'd look up row two to start the next one. |
| 9:02 | We could skip the eight lookups in between, because we've already got all their characters. |
| 9:09 | A row that still has its own entry in the shorter list is called a kept row. |
| 9:14 | We'll mark those rows in gold. |
| 9:16 | So why keep row two and skip row five? |
| 9:20 | They both start with a space. |
| 9:23 | Look at the bottom of row five. |
| 9:25 | The letter A belongs to a group of three. |
| 9:28 | That gives us a ribbon coming into row five. |
| 9:31 | We can join it to the path out, and go straight through. |
| 9:35 | Now look at the punctuation mark at the bottom of row two. |
| 9:38 | There are only two of those marks together. |
| 9:41 | A join costs about the same however many lines are in the ribbon, and for two lines it isn't worth it. |
| 9:47 | So row two keeps its own entry. |
| 9:49 | In our example, we keep every row where the bottom character stands alone or comes in a pair. |
| 9:55 | The starting row always gets an entry of its own, whatever is at the bottom. |
| 10:00 | That leaves six stops. |
| 10:03 | Now let's see exactly what goes into the first entry. |

**The first return**

| time | narrator |
|---|---|
| 10:09 | Let's check that shortcut. |
| 10:12 | Starting at row fourteen, follow the ordinary walk, one step at a time. |
| 10:18 | Watch for the first gold row we reach after we leave. |
| 10:22 | We've reached row two. |
| 10:24 | Look at what we've written. |
| 10:25 | It's the phrase "a banana", including the punctuation mark immediately after it. |
| 10:30 | That's nine characters in all. |
| 10:32 | This is our first return to a gold row. |
| 10:35 | We started at fourteen and arrived at two. |
| 10:39 | Returning just means we've reached one of the gold rows again. |
| 10:43 | We call the piece of text we wrote on the way a first-return word. |
| 10:48 | So the entry for row fourteen gives us two things. |
| 10:52 | It holds the nine characters to write, and the number of the next row to visit, which is row two. |
| 10:59 | What about the space that comes next? |
| 11:01 | Which hop writes it? |
| 11:04 | The hop from row two writes that space and takes us to row thirteen. |
| 11:09 | A single space can be a whole first-return word. |
| 11:12 | We found that first word by taking all nine steps. |
| 11:16 | If the decoder has to do that anyway, where's the saving? |

**Joining two ribbons**

| time | narrator |
|---|---|
| 11:24 | The decoder can build several pieces of text at once. |
| 11:28 | Let's see how it does that using just the two outside columns. |
| 11:33 | Look at the six rows on the far right. |
| 11:35 | Each ends with the letter A. |
| 11:37 | If we follow a line down to one of those A's, what will we write next? |
| 11:45 | At the top of that row is the letter N. |
| 11:48 | So we'll write the A and then the N. |
| 11:51 | Now look at the other five rows. |
| 11:53 | Every one of them gives us the same pair. |
| 11:55 | We can pass straight through all six rows because none of them is a gold stop. |
| 12:00 | One ribbon brings us in, and another takes us out. |
| 12:04 | We can join the two ribbons. |
| 12:06 | One join has given us six shortcuts. |
| 12:09 | Each shortcut writes two letters. |
| 12:11 | Now look at the three rows just to the left. |
| 12:14 | They end in a space and start with the letter B. |
| 12:18 | What will the next join write? |
| 12:21 | A space followed by the letter B. |
| 12:24 | Follow those three paths down to the B's, and straight up. |
| 12:29 | They lead into the ribbon that writes the A and the N. |
| 12:32 | That ribbon has six paths. |
| 12:35 | How many of the six do we need? |
| 12:38 | Only three. |
| 12:40 | We split the wide ribbon down the middle. |
| 12:43 | We join the three paths that line up, and leave the other three for later. |
| 12:47 | Each of the three new paths now writes a space followed by the first three letters of banana. |

**What goes in each entry?**

| time | narrator |
|---|---|
| 12:58 | Every time we join two paths, we keep the characters from both, in the order the ordinary walk would have written them. |
| 13:05 | The three paths that we left for later are joined in the same way. |
| 13:14 | Watch what happens when a path reaches a gold row. |
| 13:17 | That's where one hop ends and the next begins. |
| 13:26 | Now all six entries are ready. |
| 13:28 | It took fourteen joins, and we never had to follow the walk to make them. |
| 13:33 | Let's check the entry for our starting row. |
| 13:37 | It gives us the nine characters we found earlier, and it sends us to row two. |
| 13:43 | Both answers agree with the ordinary walk. |
| 13:46 | This way of building a shorter walk is called first-return induction. |
| 13:51 | There is a mathematical proof that a join never changes what the walk writes, or where it goes next. |
| 13:57 | A program called Lean has checked that proof. |
| 14:01 | It is about the method, and not about every line of the decoder. |

**Six hops**

| time | narrator |
|---|---|
| 14:08 | Let's read our text using just the six gold rows. |
| 14:12 | The first hop starts at row fourteen and takes us to row two. |
| 14:16 | The second writes a single space. |
| 14:21 | Now follow the remaining four hops. |
| 14:26 | Watch for the count that bzip2 wrote when it shortened the exclamation marks. |
| 14:32 | There's the count. |
| 14:33 | It tells us to write two more exclamation marks. |
| 14:38 | That gives us all six, and our original text is back. |
| 14:42 | The ordinary walk took thirty-three steps. |
| 14:45 | We did some work in advance, making fourteen joins. |
| 14:48 | Then the walk itself took just six hops. |

**A block from Wikidata**

| time | narrator |
|---|---|
| 14:55 | How much of the walk can we save on a much larger block? |
| 14:59 | This is one block from a Wikidata file. |
| 15:03 | It has nearly nine hundred thousand rows. |
| 15:07 | As before, gold marks the rows that keep their own entries. |
| 15:13 | For the banana example, we made ribbons as soon as we found three matching characters together. |
| 15:18 | We chose three so we could see the method at work. |
| 15:22 | For real files, mibz2 asks for more. |
| 15:25 | It only makes a ribbon where at least seventeen matching characters stand together. |
| 15:31 | With that rule, our little example wouldn't have had any ribbons at all. |
| 15:35 | But in this block, about nine out of every ten rows belong to ribbons. |
| 15:40 | That leaves just one in ten as a separate stop. |
| 15:44 | So the walk goes from nearly nine hundred thousand steps to about ninety thousand hops. |
| 15:50 | It took about eleven thousand joins to prepare those hops. |
| 15:54 | A single join can help thousands of paths at once when the ribbons are wide enough. |
| 16:00 | Each hop can still leave the processor waiting for the next row. |
| 16:04 | But a walk doesn't have to begin at the start of the text. |
| 16:07 | It can set off from any gold row, and write a different piece of the text from there. |
| 16:12 | So on this block, one thread takes turns with twelve walks. |
| 16:17 | While one of them waits for a reply from memory, the others can move ahead. |
| 16:22 | At the end, their pieces are put in the right order. |

**Where does the time go?**

| time | narrator |
|---|---|
| 16:29 | On the Wikidata block, the shorter walk needs about a tenth as many steps. |
| 16:34 | Does that make the whole decoder ten times faster? |
| 16:38 | No. |
| 16:39 | The decoder still has to unpack the data and check the result. |
| 16:43 | And there's a cost to building the shorter walk in the first place. |
| 16:46 | This bar shows where one thread spent its time decoding the Wikidata file. |
| 16:53 | Find the part where it prepares the shortcuts. |
| 16:56 | Now compare it with the time spent following the hops and writing the text. |
| 17:02 | On this test, preparing the shortcuts actually took a little longer than using them. |
| 17:07 | Even so, it was worth it. |
| 17:09 | When mibz2 first began to use this method, it decoded the Wikidata file seven to eleven percent faster, on eight threads or more. |
| 17:19 | So when is it worth doing? |
| 17:21 | On Wikidata, long runs let each join help many paths. |
| 17:26 | In ordinary prose, the runs are often much shorter. |
| 17:30 | Too many rows would still need their own entries. |
| 17:32 | In that case, mibz2 can visit every row and overlap the waits by following several paths at once. |
| 17:41 | It chooses how to handle each block for you. |

**Three ways to call it**

| time | narrator |
|---|---|
| 17:47 | What you do choose is how to hand over the file. |
| 17:51 | A large file has many blocks, and several threads can share them, once they know where each block starts. |
| 17:58 | We'll compare three of mibz2's calls, which are the parallel reader, the in-memory reader, and decode parallel. |
| 18:04 | The parallel reader is made for a stream, where the file arrives piece by piece. |
| 18:10 | The letters in a block are stored as codes of different lengths, and nothing marks where one ends. |
| 18:16 | You have to read one code to find the next. |
| 18:20 | In this call, a single thread reads through the codes of every block, one after another. |
| 18:26 | That way it knows exactly where each block ends, and it hands the blocks to the other threads. |
| 18:32 | More threads help until all of them are waiting for that one. |
| 18:37 | On our ten-core computer, that happened at about eight threads, with a little under six gigabytes of text a second. |
| 18:46 | The in-memory reader is made for a compressed file that is already in memory as a whole. |
| 18:52 | Every block begins with the same mark, so all the threads can search for those marks at the same time, and then each one reads its own blocks. |
| 19:02 | Nobody has to wait for a single reader. |
| 19:06 | mibz2 does this on Linux, with an Intel or AMD processor that has, as a rule, at least eight cores. |
| 19:13 | Elsewhere, this call works like the first one. |
| 19:16 | On our computer, with ten threads, it reached nearly eight gigabytes a second, and then all ten cores were busy. |

**Choosing a call**

| time | narrator |
|---|---|
| 19:28 | Both of these readers give you the text piece by piece, and they use the same few pieces of memory again and again. |
| 19:36 | The third call, decode parallel, gives you the whole text in one piece. |
| 19:41 | For that it needs new memory for the whole text, and preparing new memory takes time. |
| 19:47 | It ran at about six gigabytes a second, and nothing comes back until everything is done. |
| 19:53 | So if your file arrives as a stream, use the parallel reader. |
| 19:57 | If the whole file is already in memory, use the in-memory reader. |
| 20:02 | And if it is in memory and you need the whole text at once, use decode parallel. |
| 20:07 | These speeds are for Wikidata. |
| 20:10 | Ordinary written text is several times slower, so do measure with your own files. |

**Fewer steps**

| time | narrator |
|---|---|
| 20:20 | Remember the first nine characters of our little text? |
| 20:24 | The ordinary walk needed nine steps to write them. |
| 20:27 | With the shorter list, one hop wrote all nine and left us in exactly the same place, ready to write the space. |
| 20:34 | That's what mibz2 gains when long runs let it join many paths at once. |
| 20:39 | We get every character back, with fewer trips to memory to find out what comes next. |

</details>
<!-- film:end transcript -->
