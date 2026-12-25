# Narration script

The film is 11:08.33 long: 20050 frames at 30 a second. The picture is cut to a recording of these lines. A line starts at
its time and is spoken for so many seconds; then the narrator is silent for as long as the next column says, while
the viewer looks. Times are minutes, seconds and hundredths, each the time of a frame, and frames count from 0.

[`narration.srt`](narration.srt) has the same lines and times for a program to read. Both are written by the film
itself, `cargo run --release --bin words script` and `words srt`, and a test compares them with it.

## 1. The promise (0:00.00 to 0:46.90)

### Promise: 0:00.00 to 0:46.90, frames 0 to 1406

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 0:00.40 | 12 | 9.4 | 0.5 | When bzip2 compresses a file, it first shuffles the letters, so that equal ones end up side by side, where they pack into very little space. |  |
| 0:10.30 | 309 | 11.5 | 0.7 | To get the file back, that shuffle has to be undone, and the ordinary way is to follow a trail through memory, where each letter tells you where to find the next. |  |
| 0:22.53 | 676 | 5.1 | 0.5 | For this little text, that takes thirty-three steps, each waiting for the one before. |  |
| 0:28.17 | 845 | 6.9 | 0.5 | But some stretches of the trail run side by side, and mibz2 joins those together before it sets off. |  |
| 0:35.60 | 1068 | 2.3 | 1.3 | After that, six hops are enough. |  |
| 0:39.20 | 1176 | 6.9 | 1.2 | We'll see how it works, when it pays, and which of mibz2's calls will suit your own program best. |  |

## 2. Sorting the rotations (0:46.90 to 2:04.77)

### Sort: 0:46.90 to 2:04.77, frames 1407 to 3742

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 0:47.30 | 1419 | 2.7 | 0.5 | This is the text we'll use throughout. |  |
| 0:50.50 | 1515 | 6.9 | 0.7 | bzip2 begins by shortening long repeats, so these six exclamation marks become four, and a count of two more. |  |
| 0:58.13 | 1744 | 2.0 | 0.5 | Next, picture a square table. |  |
| 1:00.60 | 1818 | 2.7 | 0.5 | The first row is the text itself. |  |
| 1:03.77 | 1913 | 6.9 | 0.5 | The second is the text rotated by one place, so its first letter has gone round to the back. |  |
| 1:11.20 | 2136 | 6.5 | 0.5 | Each new row is rotated by one more, until every letter has had its turn at the front. |  |
| 1:18.23 | 2347 | 3.7 | 1.2 | Then the rows are sorted, like words in a dictionary. |  |
| 1:23.20 | 2496 | 5.5 | 0.5 | This is the Burrows-Wheeler transform, and the reason for doing it is the last column. |  |
| 1:29.20 | 2676 | 3.7 | 0.5 | Look at the rows that start with the letter N. |  |
| 1:33.43 | 2803 | 11.5 | 0.5 | Because every row is a rotation, the letter at its end is the one that comes just before its start in the text, and in the word banana, that's always an A. |  |
| 1:45.43 | 3163 | 6.9 | 0.8 | So all six of these rows end in A, and the column has six of them in a run. |  |
| 1:53.10 | 3393 | 6.9 | 0.5 | bzip2 keeps only that last column, and the number of the row where the original text ended up: fourteen. | Store only the last column, and the number 14. |
| 2:00.50 | 3615 | 2.7 | 2.0 | Remarkably, that's enough to rebuild everything else. |  |

## 3. Packing the column (2:04.77 to 3:00.83)

### Pack: 2:04.77 to 3:00.83, frames 3743 to 5424

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 2:05.17 | 3755 | 2.0 | 0.5 | Runs are cheap to store. |  |
| 2:07.63 | 3829 | 5.5 | 0.8 | These thirty-three bytes pack into just sixty-six bits, plus the tables needed to read them. | Runs of equal letters pack into 66 bits. |
| 2:13.87 | 4016 | 7.6 | 0.5 | To unpack them, the decoder keeps a list of the letters in use, with the latest one always at the front. |  |
| 2:21.97 | 4259 | 3.0 | 0.5 | Most codes give a place in that list. |  |
| 2:25.50 | 4365 | 6.2 | 0.5 | This one says place two, so the letter there is written out, and moves to the front. |  |
| 2:32.20 | 4566 | 5.8 | 0.8 | The next says place three: that's a comma, and now the comma goes to the front. |  |
| 2:38.80 | 4764 | 8.0 | 0.5 | A letter that repeats is already at the front, so two special codes simply count how many more of it to write. |  |
| 2:47.27 | 5018 | 4.1 | 1.0 | That's how a run of six N's takes only three codes. |  |
| 2:52.33 | 5170 | 6.9 | 2.0 | By the end, we have the last column again: all the right letters, but still in the shuffled order. |  |

## 4. Following the trail (3:00.83 to 4:04.83)

### Trail: 3:00.83 to 4:04.83, frames 5425 to 7344

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 3:01.23 | 5437 | 2.5 | 0.9 | So how can one column give back the whole text? |  |
| 3:04.60 | 5538 | 3.6 | 0.6 | If we sort its letters, we get the first column of the table as well. |  |
| 3:08.83 | 5665 | 3.0 | 0.9 | Now we know how every row starts, and how it ends. |  |
| 3:12.77 | 5783 | 2.8 | 0.8 | To connect them, take the three rows that end in B. |  |
| 3:16.40 | 5892 | 8.8 | 0.8 | They're already in order, and if we rotate each one, so that its B moves round to the front, what follows the B hasn't changed, so they stay in order. |  |
| 3:25.97 | 6179 | 4.8 | 0.7 | The first B in one column is the first B in the other, and the same goes for every letter. | Equal letters keep their order. |
| 3:31.47 | 6344 | 4.8 | 0.7 | That gives us these lines, each linking a letter at the top to the very same letter below. |  |
| 3:36.93 | 6508 | 1.0 | 0.8 | Now we can walk. |  |
| 3:38.70 | 6561 | 5.6 | 0.7 | Start at row fourteen, follow its line down, and write the letter: an A. |  |
| 3:45.00 | 6750 | 5.7 | 0.6 | Straight above it is the letter that comes next in the text, so go up, and follow that line down. |  |
| 3:51.30 | 6939 | 0.8 | 0.8 | It's a space. |  |
| 3:52.93 | 6988 | 2.9 | 0.7 | Up again, and down, and we have a B. |  |
| 3:56.53 | 7096 | 5.5 | 3.2 | After thirty-three steps, every row has been visited once, and the text is back in order. | 33 steps write all 33 bytes, in order. |

## 5. Why it's slow (4:04.83 to 4:44.87)

### Slow: 4:04.83 to 4:44.87, frames 7345 to 8545

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 4:05.23 | 7357 | 7.5 | 0.7 | In memory, this is a single table, where each row holds one letter, and the number of the row to visit next. |  |
| 4:13.43 | 7603 | 3.2 | 0.7 | But a real block has around nine hundred thousand rows. |  |
| 4:17.37 | 7721 | 5.8 | 0.7 | Its table is too big for the fastest memory in a processor, and the trail jumps about all over it. |  |
| 4:23.87 | 7916 | 4.5 | 0.7 | On our desktop, each jump took about sixty clock cycles to bring back an answer. |  |
| 4:29.10 | 8073 | 4.3 | 0.7 | A processor can often hide a delay like that by starting the next piece of work early. |  |
| 4:34.13 | 8224 | 4.7 | 0.7 | Here it can't, because the place to look next is part of the answer it's still waiting for. | Each step waits for the one before. |
| 4:39.53 | 8386 | 3.3 | 2.4 | So the way to speed this up is to have fewer steps that wait. |  |

## 6. Rows that travel together (4:44.87 to 5:40.47)

### Together: 4:44.87 to 5:40.47, frames 8546 to 10213

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 4:45.27 | 8558 | 1.7 | 0.5 | Look again at the six N's. |  |
| 4:47.50 | 8625 | 4.6 | 0.8 | They start side by side at the top, and they land side by side below. |  |
| 4:52.93 | 8788 | 6.0 | 0.8 | That's no accident: equal letters keep their order, so a run of the same letter always travels together. |  |
| 4:59.67 | 8990 | 6.7 | 1.4 | Instead of six lines, we can draw one ribbon, and one ribbon would do just as well for six thousand rows. |  |
| 5:07.77 | 9233 | 2.4 | 0.4 | This only saves work where the runs are long. |  |
| 5:10.53 | 9316 | 8.6 | 0.9 | So the long runs become ribbons, and the rows in short runs are kept as they are, together with row fourteen, where the text starts. |  |
| 5:20.00 | 9600 | 3.0 | 1.5 | Those are the rows in gold, and there are six of them. | Long runs become ribbons. Rows of short runs are kept. |
| 5:24.50 | 9735 | 3.6 | 0.7 | Here is a real block, from a large file of Wikidata. |  |
| 5:28.83 | 9865 | 5.3 | 0.8 | Only about seven runs in a hundred are long, yet they hold ninety per cent of the rows. |  |
| 5:34.90 | 10047 | 3.2 | 2.8 | So the question is whether we can follow a whole ribbon at once. | In a real block, 6.7% of the runs hold 90% of the rows. |

## 7. First return (5:40.47 to 6:21.10)

### FirstReturn: 5:40.47 to 6:21.10, frames 10214 to 11432

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 5:40.87 | 10226 | 3.5 | 0.8 | Suppose for a moment that we could already read the text. |  |
| 5:45.13 | 10354 | 4.5 | 1.7 | Start at a gold row, and read until you next arrive at a gold row. |  |
| 5:51.30 | 10539 | 5.5 | 0.7 | That's called a first return, and the letters you pass on the way are its return word. | A return word: from one kept row to the next. |
| 5:57.50 | 10725 | 5.1 | 0.7 | Each of the six gold rows has one, and between them they spell out the entire text. |  |
| 6:03.30 | 10899 | 3.6 | 0.7 | With those six words, we could cross it in six hops. |  |
| 6:07.63 | 11029 | 5.5 | 0.9 | The trouble is that the decoder doesn't have the text, because that's the very thing it's trying to find. |  |
| 6:14.03 | 11221 | 4.8 | 2.7 | So it has to build the words from the ribbons alone, and we'll clear a space for them on the left. |  |

## 8. The joins (6:21.10 to 7:51.37)

### Joining: 6:21.10 to 7:51.37, frames 11433 to 14140

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 6:21.50 | 11445 | 2.7 | 0.5 | We begin with the last six rows. |  |
| 6:24.67 | 11540 | 7.6 | 0.5 | They end in A and start with N, so in the text, each of these A's is followed by an N. |  |
| 6:32.77 | 11783 | 8.7 | 0.5 | The ribbon shows us where those N's are, so we can pick up all six A's at once, and set them down on top. |  |
| 6:41.93 | 12058 | 6.2 | 0.8 | That was one join, and it has saved a step in six different places in the text. | One join. Six places in the text. |
| 6:48.90 | 12267 | 7.6 | 0.7 | The next three rows end in a space and start with B, so the spaces go on top of the B's. |  |
| 6:57.23 | 12517 | 6.2 | 0.5 | The third join is a little different, because three rows meet a ribbon that is six wide. |  |
| 7:03.93 | 12718 | 4.1 | 0.5 | So we cut the ribbon, and join the half that fits. |  |
| 7:08.53 | 12856 | 8.0 | 1.5 | The text shows us why: the pair A N turns up six times, but only three of those come after a B. |  |
| 7:18.03 | 13141 | 6.9 | 2.5 | Those are all the moves we need, and with every join, the stacks hold longer pieces of the text. |  |
| 7:27.43 | 13423 | 3.4 | 0.5 | This chart counts the rows that each join moved. |  |
| 7:31.33 | 13540 | 6.2 | 0.5 | They all cost about the same, because a ribbon is a single entry however wide it is. |  |
| 7:38.03 | 13741 | 5.1 | 0.7 | In our real block, the largest join moved almost twelve thousand rows at once. |  |
| 7:43.90 | 13917 | 5.2 | 2.7 | After fourteen joins, only the gold rows are left, each with its finished word. | 14 joins make this map: six hops, not 33. |

## 9. Six hops (7:51.37 to 8:47.40)

### Hops: 7:51.37 to 8:47.40, frames 14141 to 15821

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 7:51.77 | 14153 | 1.9 | 0.5 | Are they the right words? |  |
| 7:54.20 | 14226 | 10.1 | 0.5 | If we unroll one along the text, it matches the nine letters that the original walk wrote one by one, and the other words fill in the rest. |  |
| 8:04.80 | 14544 | 7.3 | 0.7 | This method is called first-return induction, and a model of it has been proved correct in Lean, a proof checker. | This method is called first-return induction. |
| 8:12.80 | 14784 | 10.1 | 0.5 | Now we can take the walk again, by the same rules as before, only this time there are just six lines, and each one carries a whole word. |  |
| 8:23.40 | 15102 | 2.7 | 2.2 | Six hops, and the text is complete. |  |
| 8:28.30 | 15249 | 6.2 | 0.5 | In the real block, about eleven thousand joins turn nine hundred thousand steps into ninety thousand hops. | Here 11,215 joins turn 899,931 steps into 89,874 hops. |
| 8:35.00 | 15450 | 10.1 | 2.7 | Those still have to wait for memory, so mibz2 sends out twelve walkers from different places in the text, and while one is waiting, the others move on. |  |

## 10. What does it save? (8:47.40 to 9:30.57)

### Save: 8:47.40 to 9:30.57, frames 15822 to 17116

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 8:47.80 | 15834 | 4.1 | 0.5 | So does ten times fewer steps make it ten times faster? |  |
| 8:52.37 | 15971 | 9.7 | 0.5 | No, because the map of words has to be built first, and on one thread that takes slightly longer than following it and writing out the text. |  |
| 9:02.60 | 16278 | 5.5 | 0.7 | The rest of the job, unpacking and checking, takes as long as it ever did. |  |
| 9:08.83 | 16465 | 3.0 | 0.5 | It also depends on what's in the file. |  |
| 9:12.37 | 16571 | 4.1 | 0.5 | Wikidata has long runs, so there the map earns its keep. |  |
| 9:16.93 | 16708 | 8.3 | 0.5 | Ordinary prose has short ones, so mibz2 visits every row after all, but in thirty-two places at once, so that the waits overlap. |  |
| 9:25.77 | 16973 | 3.0 | 2.2 | It decides that for you, block by block. |  |

## 11. Which call should you use? (9:30.57 to 10:46.93)

### Calls: 9:30.57 to 10:46.93, frames 17117 to 19407

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 9:30.97 | 17129 | 2.6 | 0.7 | What you do choose is how to hand over the file. |  |
| 9:34.27 | 17228 | 6.0 | 0.7 | A large file has many blocks, and each can be decoded separately, so there's work for every core. |  |
| 9:41.00 | 17430 | 3.6 | 0.7 | If your data arrives as a stream, use the parallel reader. |  |
| 9:45.30 | 17559 | 7.3 | 0.7 | You can't tell where one block ends without reading its codes, so a single thread reads ahead, and passes the blocks to the others. |  |
| 9:53.33 | 17800 | 2.6 | 0.7 | Adding threads helps until they catch up with that one. |  |
| 9:56.70 | 17901 | 5.7 | 0.7 | On our ten-core desktop, that happened at about eight threads, and just under six gigabytes a second. |  |
| 10:03.17 | 18095 | 3.4 | 0.6 | If you have the whole file in memory, use the in-memory reader. |  |
| 10:07.20 | 18216 | 5.3 | 0.8 | Every block starts with a recognisable mark, so all the threads can search for those marks together. |  |
| 10:13.30 | 18399 | 3.4 | 0.7 | With ten threads, that reached nearly eight gigabytes a second. |  |
| 10:17.43 | 18523 | 2.5 | 0.7 | Both of those hand you the output piece by piece. |  |
| 10:20.63 | 18619 | 3.2 | 0.7 | If you need it all in one piece, use decode parallel. |  |
| 10:24.60 | 18738 | 8.2 | 0.7 | Nothing comes back until everything is done, and it needs new memory for the entire output, so it ran at about six gigabytes a second. |  |
| 10:33.53 | 19006 | 3.7 | 0.2 | Those speeds are for Wikidata, which packs down eighteen to one. |  |
| 10:37.40 | 19122 | 4.4 | 0.8 | Prose is several times slower, so do measure with your own files. |  |
| 10:42.60 | 19278 | 1.5 | 3.2 | This table brings it all together. |  |

## 12. Less to wait for (10:46.93 to 11:08.33)

### Less: 10:46.93 to 11:08.33, frames 19408 to 20049

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 10:47.33 | 19420 | 9.4 | 0.5 | So bzip2 shuffles a text to make it small, and the usual way back takes a step for every byte, each one waiting for the last. |  |
| 10:57.20 | 19716 | 8.3 | 2.8 | mibz2 first joins up the rows that travel together, and where the runs are long, that leaves far fewer steps to wait for. | Join what travels together, and wait for less. |
