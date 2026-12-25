# Narration script

The film is 10:07.50 long: 18225 frames at 30 a second. The picture is cut to a recording of these lines. A line starts at
its time and is spoken for so many seconds; then the narrator is silent for as long as the next column says, while
the viewer looks. Times are minutes, seconds and hundredths, each the time of a frame, and frames count from 0.

[`narration.srt`](narration.srt) has the same lines and times for a program to read. Both are written by the film
itself, `cargo run --release --bin words script` and `words srt`, and a test compares them with it.

## 1. The promise (0:00.00 to 0:40.63)

### Promise: 0:00.00 to 0:40.63, frames 0 to 1218

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 0:00.40 | 12 | 8.4 | 0.7 | When bzip2 compresses a file, it first shuffles the letters, so that equal ones end up side by side, where they pack into very little space. |  |
| 0:09.50 | 285 | 8.2 | 0.4 | To get the file back, that shuffle has to be undone, and the ordinary way is to follow a trail through memory, where each letter tells you where to find the next. |  |
| 0:18.10 | 543 | 4.9 | 0.7 | For this little text, that takes thirty-three steps, each waiting for the one before. |  |
| 0:23.73 | 712 | 5.9 | 0.9 | But some stretches of the trail run side by side, and mibz2 joins those together before it sets off. |  |
| 0:30.53 | 916 | 2.0 | 1.3 | After that, six hops are enough. |  |
| 0:33.83 | 1015 | 6.0 | 1.2 | We'll see how it works, when it pays, and which of mibz2's calls will suit your own program best. |  |

## 2. Sorting the rotations (0:40.63 to 1:45.03)

### Sort: 0:40.63 to 1:45.03, frames 1219 to 3150

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 0:41.03 | 1231 | 2.0 | 0.9 | This is the text we'll use throughout. |  |
| 0:43.87 | 1316 | 7.7 | 0.7 | bzip2 begins by shortening long repeats, so these six exclamation marks become four, and a count of two more. |  |
| 0:52.23 | 1567 | 2.1 | 0.6 | Next, picture a square table. |  |
| 0:54.93 | 1648 | 1.8 | 0.6 | The first row is the text itself. |  |
| 0:57.40 | 1722 | 5.4 | 0.5 | The second is the text rotated by one place, so its first letter has gone round to the back. |  |
| 1:03.30 | 1899 | 4.9 | 0.8 | Each new row is rotated by one more, until every letter has had its turn at the front. |  |
| 1:09.00 | 2070 | 3.4 | 0.8 | Then the rows are sorted, like words in a dictionary. |  |
| 1:13.20 | 2196 | 1.9 | 0.6 | This is the Burrows-Wheeler transform. |  |
| 1:15.67 | 2270 | 2.6 | 0.8 | Look at the rows that start with the letter N. |  |
| 1:19.00 | 2370 | 8.2 | 0.9 | Because every row is a rotation, the letter at its end is the one that comes just before its start in the text, and in the word banana, that's always an A. |  |
| 1:28.10 | 2643 | 4.8 | 0.7 | So all six of these rows end in A, and the column has six of them in a run. |  |
| 1:33.57 | 2807 | 5.4 | 0.7 | bzip2 keeps only that last column, and the number of the row where the original text ended up: fourteen. | Store only the last column, and the number 14. |
| 1:39.60 | 2988 | 3.8 | 2.0 | Remarkably, that's enough to rebuild everything else. |  |

## 3. Packing the column (1:45.03 to 2:23.33)

### Pack: 1:45.03 to 2:23.33, frames 3151 to 4299

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 1:45.43 | 3163 | 1.5 | 0.3 | Runs are cheap to store. |  |
| 1:47.20 | 3216 | 4.8 | 0.7 | These thirty-three bytes pack into just sixty-six bits, plus the tables needed to read them. | Runs of equal letters pack into 66 bits. |
| 1:52.73 | 3382 | 4.9 | 0.7 | To unpack them, the decoder keeps a list of the letters in use, with the latest one always at the front. |  |
| 1:58.33 | 3550 | 1.9 | 0.6 | Most codes give a place in that list. |  |
| 2:00.90 | 3627 | 4.8 | 0.7 | This one says place two, so the letter there is written out, and moves to the front. |  |
| 2:06.43 | 3793 | 4.8 | 0.8 | The next says place three: that's a comma, and now the comma goes to the front. |  |
| 2:11.97 | 3959 | 2.2 | 2.5 | A letter that repeats is already at the front. | Codes A and B count repeats of the front letter. |
| 2:16.67 | 4100 | 1.5 | 1.0 | That gives us the column again. |  |
| 2:19.13 | 4174 | 2.6 | 2.0 | It has all the right letters, in the wrong order. |  |

## 4. Following the trail (2:23.33 to 3:27.33)

### Trail: 2:23.33 to 3:27.33, frames 4300 to 6219

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 2:23.73 | 4312 | 2.5 | 0.9 | So how can one column give back the whole text? |  |
| 2:27.10 | 4413 | 3.6 | 0.6 | If we sort its letters, we get the first column of the table as well. |  |
| 2:31.33 | 4540 | 3.0 | 0.9 | Now we know how every row starts, and how it ends. |  |
| 2:35.27 | 4658 | 2.8 | 0.8 | To connect them, take the three rows that end in B. |  |
| 2:38.90 | 4767 | 8.8 | 0.8 | They're already in order, and if we rotate each one, so that its B moves round to the front, what follows the B hasn't changed, so they stay in order. |  |
| 2:48.47 | 5054 | 4.8 | 0.7 | The first B in one column is the first B in the other, and the same goes for every letter. | Equal letters keep their order. |
| 2:53.97 | 5219 | 4.8 | 0.7 | That gives us these lines, each linking a letter at the top to the very same letter below. |  |
| 2:59.43 | 5383 | 1.0 | 0.8 | Now we can walk. |  |
| 3:01.20 | 5436 | 5.6 | 0.7 | Start at row fourteen, follow its line down, and write the letter: an A. |  |
| 3:07.50 | 5625 | 5.7 | 0.6 | Straight above it is the letter that comes next in the text, so go up, and follow that line down. |  |
| 3:13.80 | 5814 | 0.8 | 0.8 | It's a space. |  |
| 3:15.43 | 5863 | 2.9 | 0.7 | Up again, and down, and we have a B. |  |
| 3:19.03 | 5971 | 5.5 | 3.2 | After thirty-three steps, every row has been visited once, and the text is back in order. | 33 steps write all 33 bytes, in order. |

## 5. Why it's slow (3:27.33 to 4:07.37)

### Slow: 3:27.33 to 4:07.37, frames 6220 to 7420

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 3:27.73 | 6232 | 7.5 | 0.7 | In memory, this is a single table, where each row holds one letter, and the number of the row to visit next. |  |
| 3:35.93 | 6478 | 3.2 | 0.7 | But a real block has around nine hundred thousand rows. |  |
| 3:39.87 | 6596 | 5.8 | 0.7 | Its table is too big for the fastest memory in a processor, and the trail jumps about all over it. |  |
| 3:46.37 | 6791 | 4.5 | 0.7 | On our desktop, each jump took about sixty clock cycles to bring back an answer. |  |
| 3:51.60 | 6948 | 4.3 | 0.7 | A processor can often hide a delay like that by starting the next piece of work early. |  |
| 3:56.63 | 7099 | 4.7 | 0.7 | Here it can't, because the place to look next is part of the answer it's still waiting for. | Each step waits for the one before. |
| 4:02.03 | 7261 | 3.3 | 2.4 | So the way to speed this up is to have fewer steps that wait. |  |

## 6. Rows that travel together (4:07.37 to 5:02.97)

### Together: 4:07.37 to 5:02.97, frames 7421 to 9088

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 4:07.77 | 7433 | 1.7 | 0.5 | Look again at the six N's. |  |
| 4:10.00 | 7500 | 4.6 | 0.8 | They start side by side at the top, and they land side by side below. |  |
| 4:15.43 | 7663 | 6.0 | 0.8 | That's no accident: equal letters keep their order, so a run of the same letter always travels together. |  |
| 4:22.17 | 7865 | 6.7 | 1.4 | Instead of six lines, we can draw one ribbon, and one ribbon would do just as well for six thousand rows. |  |
| 4:30.27 | 8108 | 2.4 | 0.4 | This only saves work where the runs are long. |  |
| 4:33.03 | 8191 | 8.6 | 0.9 | So the long runs become ribbons, and the rows in short runs are kept as they are, together with row fourteen, where the text starts. |  |
| 4:42.50 | 8475 | 3.0 | 1.5 | Those are the rows in gold, and there are six of them. | Long runs become ribbons. Rows of short runs are kept. |
| 4:47.00 | 8610 | 3.6 | 0.7 | Here is a real block, from a large file of Wikidata. |  |
| 4:51.33 | 8740 | 5.3 | 0.8 | Only about seven runs in a hundred are long, yet they hold ninety per cent of the rows. |  |
| 4:57.40 | 8922 | 3.2 | 2.8 | So the question is whether we can follow a whole ribbon at once. | In a real block, 6.7% of the runs hold 90% of the rows. |

## 7. First return (5:02.97 to 5:43.60)

### FirstReturn: 5:02.97 to 5:43.60, frames 9089 to 10307

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 5:03.37 | 9101 | 3.5 | 0.8 | Suppose for a moment that we could already read the text. |  |
| 5:07.63 | 9229 | 4.5 | 1.7 | Start at a gold row, and read until you next arrive at a gold row. |  |
| 5:13.80 | 9414 | 5.5 | 0.7 | That's called a first return, and the letters you pass on the way are its return word. | A return word: from one kept row to the next. |
| 5:20.00 | 9600 | 5.1 | 0.7 | Each of the six gold rows has one, and between them they spell out the entire text. |  |
| 5:25.80 | 9774 | 3.6 | 0.7 | With those six words, we could cross it in six hops. |  |
| 5:30.13 | 9904 | 5.5 | 0.9 | The trouble is that the decoder doesn't have the text, because that's the very thing it's trying to find. |  |
| 5:36.53 | 10096 | 4.8 | 2.7 | So it has to build the words from the ribbons alone, and we'll clear a space for them on the left. |  |

## 8. The joins (5:43.60 to 7:03.83)

### Joining: 5:43.60 to 7:03.83, frames 10308 to 12714

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 5:44.00 | 10320 | 2.6 | 0.6 | We begin with the last six rows. |  |
| 5:47.27 | 10418 | 6.6 | 0.7 | They end in A and start with N, so in the text, each of these A's is followed by an N. |  |
| 5:54.57 | 10637 | 6.6 | 0.7 | The ribbon shows us where those N's are, so we can pick up all six A's at once, and set them down on top. |  |
| 6:01.87 | 10856 | 4.3 | 1.2 | That was one join, and it has saved a step in six different places in the text. | One join. Six places in the text. |
| 6:07.37 | 11021 | 5.3 | 0.8 | The next three rows end in a space and start with B, so the spaces go on top of the B's. |  |
| 6:13.47 | 11204 | 4.9 | 0.8 | The third join is a little different, because three rows meet a ribbon that is six wide. |  |
| 6:19.20 | 11376 | 2.7 | 0.8 | So we cut the ribbon, and join the half that fits. |  |
| 6:22.70 | 11481 | 8.8 | 1.1 | The text shows us why: the pair A N turns up six times, but only three of those come after a B. |  |
| 6:32.57 | 11777 | 7.1 | 3.1 | Those are all the moves we need, and with every join, the stacks hold longer pieces of the text. |  |
| 6:42.77 | 12083 | 2.7 | 0.7 | This chart counts the rows that each join moved. |  |
| 6:46.20 | 12186 | 4.6 | 1.0 | They all cost about the same, because a ribbon is a single entry however wide it is. |  |
| 6:51.83 | 12355 | 4.7 | 1.0 | In our real block, the largest join moved almost twelve thousand rows at once. |  |
| 6:57.53 | 12526 | 4.0 | 2.7 | After fourteen joins, only the gold rows are left, each with its finished word. | 14 joins make this map: six hops, not 33. |

## 9. Six hops (7:03.83 to 7:53.57)

### Hops: 7:03.83 to 7:53.57, frames 12715 to 14206

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 7:04.23 | 12727 | 2.3 | 0.4 | Are they the right words? |  |
| 7:07.00 | 12810 | 8.3 | 0.8 | If we unroll one along the text, it matches the nine letters that the original walk wrote one by one, and the other words fill in the rest. |  |
| 7:16.07 | 13082 | 6.9 | 0.5 | This method is called first-return induction, and a model of it has been proved correct in Lean, a proof checker. | This method is called first-return induction. |
| 7:23.50 | 13305 | 7.4 | 0.6 | Now we can take the walk again, by the same rules as before, only this time there are just six lines, and each one carries a whole word. |  |
| 7:31.53 | 13546 | 2.4 | 1.9 | Six hops, and the text is complete. |  |
| 7:35.87 | 13676 | 6.1 | 0.5 | In the real block, about eleven thousand joins turn nine hundred thousand steps into ninety thousand hops. | Here 11,215 joins turn 899,931 steps into 89,874 hops. |
| 7:42.40 | 13872 | 8.9 | 2.7 | Those still have to wait for memory, so mibz2 sends out twelve walkers from different places in the text, and while one is waiting, the others move on. |  |

## 10. What does it save? (7:53.57 to 8:31.67)

### Save: 7:53.57 to 8:31.67, frames 14207 to 15349

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 7:53.97 | 14219 | 3.8 | 0.8 | So does ten times fewer steps make it ten times faster? |  |
| 7:58.63 | 14359 | 7.6 | 0.8 | No, because the map of words has to be built first, and on one thread that takes slightly longer than following it and writing out the text. |  |
| 8:07.03 | 14611 | 3.9 | 0.8 | The rest of the job, unpacking and checking, takes as long as it ever did. |  |
| 8:11.73 | 14752 | 2.1 | 0.6 | It also depends on what's in the file. |  |
| 8:14.40 | 14832 | 3.8 | 0.8 | Wikidata has long runs, so there the map earns its keep. |  |
| 8:18.93 | 14968 | 8.0 | 0.7 | Ordinary prose has short ones, so mibz2 visits every row after all, but in thirty-two places at once, so that the waits overlap. |  |
| 8:27.60 | 15228 | 2.3 | 2.2 | It decides that for you, block by block. |  |

## 11. Which call should you use? (8:31.67 to 9:48.00)

### Calls: 8:31.67 to 9:48.00, frames 15350 to 17639

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 8:32.07 | 15362 | 2.5 | 0.7 | What you do choose is how to hand over the file. |  |
| 8:35.33 | 15460 | 6.0 | 0.7 | A large file has many blocks, and each can be decoded separately, so there's work for every core. |  |
| 8:42.07 | 15662 | 3.6 | 0.7 | If your data arrives as a stream, use the parallel reader. |  |
| 8:46.40 | 15792 | 7.3 | 0.7 | You can't tell where one block ends without reading its codes, so a single thread reads ahead, and passes the blocks to the others. |  |
| 8:54.43 | 16033 | 2.6 | 0.7 | Adding threads helps until they catch up with that one. |  |
| 8:57.80 | 16134 | 5.7 | 0.7 | On our ten-core desktop, that happened at about eight threads, and just under six gigabytes a second. |  |
| 9:04.27 | 16328 | 3.4 | 0.6 | If you have the whole file in memory, use the in-memory reader. |  |
| 9:08.27 | 16448 | 5.3 | 0.8 | Every block starts with a recognisable mark, so all the threads can search for those marks together. |  |
| 9:14.37 | 16631 | 3.4 | 0.7 | With ten threads, that reached nearly eight gigabytes a second. |  |
| 9:18.50 | 16755 | 2.5 | 0.7 | Both of those hand you the output piece by piece. |  |
| 9:21.70 | 16851 | 3.3 | 0.7 | If you need it all in one piece, use decode parallel. |  |
| 9:25.67 | 16970 | 8.2 | 0.7 | Nothing comes back until everything is done, and it needs new memory for the entire output, so it ran at about six gigabytes a second. |  |
| 9:34.63 | 17239 | 3.7 | 0.2 | Those speeds are for Wikidata, which packs down eighteen to one. |  |
| 9:38.47 | 17354 | 4.4 | 0.9 | Prose is several times slower, so do measure with your own files. |  |
| 9:43.70 | 17511 | 1.5 | 3.2 | This table brings it all together. |  |

## 12. Less to wait for (9:48.00 to 10:07.50)

### Less: 9:48.00 to 10:07.50, frames 17640 to 18224

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 9:48.40 | 17652 | 8.5 | 0.8 | So bzip2 shuffles a text to make it small, and the usual way back takes a step for every byte, each one waiting for the last. |  |
| 9:57.73 | 17932 | 7.0 | 2.8 | mibz2 first joins up the rows that travel together, and where the runs are long, that leaves far fewer steps to wait for. | Join what travels together, and wait for less. |
