# Narration script

The film is 18:08.63 long: 32659 frames at 30 a second. The picture is cut to a recording of these lines. A line starts at
its time and is spoken for so many seconds; then the narrator is silent for as long as the next column says, while
the viewer looks. Times are minutes, seconds and hundredths, each the time of a frame, and frames count from 0.

[`narration.srt`](narration.srt) has the same lines and times for a program to read. Both are written by the film
itself, `cargo run --release --bin words script` and `words srt`, and a test compares them with it.

## 1. The promise (0:00.00 to 0:54.40)

### Promise: 0:00.00 to 0:54.40, frames 0 to 1631

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 0:00.60 | 18 | 10.7 | 0.8 | When bzip2 compresses a file, it puts the letters in a different order, so that equal letters end up side by side, where they pack into very little space. |  |
| 0:12.13 | 364 | 3.9 | 0.6 | To get the file back, a decoder has to undo that shuffle. |  |
| 0:16.67 | 500 | 8.2 | 0.2 | The ordinary way is to follow a trail from one letter to the next, and only when you have found one letter do you learn where the next one is. |  |
| 0:25.13 | 754 | 5.5 | 2.9 | For this little text, that takes thirty-three steps, each waiting for the one before. |  |
| 0:33.47 | 1004 | 1.4 | 0.6 | mibz2 is a faster decoder. |  |
| 0:35.50 | 1065 | 4.7 | 0.8 | It finds steps that always go the same way, and joins them together before it sets off. |  |
| 0:41.00 | 1230 | 2.4 | 2.3 | Then six hops are enough for the same text. |  |
| 0:45.70 | 1371 | 7.2 | 4.7 | We'll see how that is possible, which files it helps with, and which of mibz2's calls suits your own program. |  |

## 2. Sorting the rotations (0:54.40 to 2:27.63)

### Sort: 0:54.40 to 2:27.63, frames 1632 to 4428

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 0:57.63 | 1729 | 4.0 | 0.8 | bzip2 cuts a large file into blocks, and packs each block separately. |  |
| 1:02.40 | 1872 | 3.6 | 1.6 | This little text is a block of its own, and we'll use it all the way through. |  |
| 1:07.60 | 2028 | 1.8 | 0.8 | bzip2 begins by shortening long repeats. |  |
| 1:10.23 | 2107 | 5.9 | 0.7 | It keeps four of these six exclamation marks, and then writes a count to say that there are two more. |  |
| 1:16.83 | 2305 | 2.4 | 0.6 | We'll meet that count again at the very end. |  |
| 1:19.87 | 2396 | 1.5 | 0.6 | Next, picture a square table. |  |
| 1:22.00 | 2460 | 1.9 | 0.3 | The first row is the text itself. |  |
| 1:24.17 | 2525 | 4.7 | 0.7 | For the second row, take the first letter off the front and put it at the back. |  |
| 1:29.60 | 2688 | 3.4 | 0.9 | Go on like this until every letter has had its turn at the front. |  |
| 1:33.90 | 2817 | 1.8 | 1.4 | These rows are called rotations. |  |
| 1:37.10 | 2913 | 4.0 | 0.9 | Then bzip2 sorts the rows, like words in a dictionary. |  |
| 1:42.00 | 3060 | 5.0 | 0.8 | The rows are numbered from zero, and our original text has ended up as row number fourteen. |  |
| 1:47.80 | 3234 | 2.2 | 0.7 | Now look at the six rows that start with N. |  |
| 1:50.70 | 3321 | 9.7 | 0.6 | In a rotation, the letter at the back is the one that came just before the front, and in the word banana, there is an A before every N. |  |
| 2:01.00 | 3630 | 7.1 | 1.8 | So all six rows end in A, and in the last column, those six A's stand side by side. |  |
| 2:09.90 | 3897 | 2.6 | 0.5 | That is why bzip2 sorts the rows. |  |
| 2:13.07 | 3992 | 5.4 | 1.7 | It collects equal letters in the last column, and this is called the Burrows-Wheeler transform. | This is called the Burrows-Wheeler transform. |
| 2:20.20 | 4206 | 5.7 | 4.0 | bzip2 needs only the last column and the row number fourteen, so it never writes out the whole table. |  |

## 3. Packing the last column (2:27.63 to 3:31.40)

### Pack: 2:27.63 to 3:31.40, frames 4429 to 6341

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 2:29.93 | 4498 | 5.2 | 0.9 | The last column is easy to pack, because the same few letters keep coming back. |  |
| 2:36.07 | 4682 | 5.3 | 0.9 | bzip2 keeps a list of the letters in use, and it stores each letter's place in that list. |  |
| 2:42.20 | 4866 | 6.5 | 0.6 | Whenever a letter is used, it moves to the front, so a letter that was used a moment ago has a small number. |  |
| 2:49.30 | 5079 | 4.0 | 0.8 | The decoder keeps the same list, so it can turn the numbers back into letters. |  |
| 2:54.13 | 5224 | 5.7 | 0.6 | Counting from zero, the first number is two, and in place two there is an exclamation mark. |  |
| 3:00.37 | 5411 | 5.5 | 0.8 | So the decoder writes an exclamation mark at the start of the last column, and moves it to the front of the list. |  |
| 3:06.63 | 5599 | 3.2 | 1.6 | The next number is three, and now that means the comma. |  |
| 3:11.47 | 5744 | 4.6 | 0.6 | When a letter repeats, bzip2 only stores how many more of it there are. |  |
| 3:16.63 | 5899 | 3.1 | 1.4 | So a run of six N's takes up hardly any space. |  |
| 3:21.17 | 6035 | 3.9 | 0.9 | At the end, the decoder has the whole last column again. |  |
| 3:25.97 | 6179 | 3.7 | 4.0 | All the right letters are there, but not in the order of the text. |  |

## 4. What comes next? (3:31.40 to 4:48.37)

### Next: 3:31.40 to 4:48.37, frames 6342 to 8650

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 3:33.70 | 6411 | 2.1 | 0.8 | How can the decoder get the text back? |  |
| 3:36.63 | 6499 | 1.4 | 1.4 | It knows that the text is row fourteen. |  |
| 3:39.43 | 6583 | 2.6 | 1.0 | Let's cheat for a moment, and look at the whole table. |  |
| 3:43.03 | 6691 | 4.8 | 0.6 | Row fourteen starts with an A, so the first letter of the text is an A. |  |
| 3:48.43 | 6853 | 0.9 | 0.9 | What comes next? |  |
| 3:50.20 | 6906 | 3.8 | 0.9 | Take that first letter, and put it at the back, as we did before. |  |
| 3:54.87 | 7046 | 2.6 | 0.9 | Now the second letter of the text is at the front. |  |
| 3:58.33 | 7150 | 4.6 | 0.5 | We have seen this rotation already, because every rotation is somewhere in the table. |  |
| 4:03.43 | 7303 | 1.4 | 1.3 | This one is row five. |  |
| 4:06.13 | 7384 | 3.9 | 0.6 | It ends in the A that we have just read, and it starts with a space. |  |
| 4:10.63 | 7519 | 3.4 | 1.8 | So the second letter of the text is a space. |  |
| 4:15.87 | 7676 | 1.2 | 0.8 | That is the whole trick. |  |
| 4:17.87 | 7736 | 6.3 | 0.6 | Find the row where our letter is at the back, and the next letter of the text is at the front of that same row. |  |
| 4:24.77 | 7943 | 2.7 | 0.7 | But the decoder doesn't have the whole table. |  |
| 4:28.17 | 8045 | 1.8 | 0.8 | It has only the last column. |  |
| 4:30.73 | 8122 | 5.3 | 0.9 | It can work out the first column, because the first column has the same letters in sorted order. |  |
| 4:36.93 | 8308 | 1.7 | 0.7 | Everything in between is gone. |  |
| 4:39.40 | 8382 | 2.9 | 0.8 | And in the last column, there are twelve A's. |  |
| 4:43.10 | 8493 | 1.8 | 5.8 | Which of them is ours? |  |

## 5. Finding the right letter (4:48.37 to 6:23.23)

### Which: 4:48.37 to 6:23.23, frames 8651 to 11496

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 4:50.67 | 8720 | 2.5 | 0.6 | Look at the twelve rows that start with A. |  |
| 4:53.80 | 8814 | 4.6 | 0.8 | They all have the same first letter, so it is the rest of the row that decides their order. |  |
| 4:59.20 | 8976 | 2.2 | 0.9 | Now move the A of each row to the back. |  |
| 5:02.27 | 9068 | 3.4 | 0.7 | The rest of the row comes to the front, and it still decides the order. |  |
| 5:06.40 | 9192 | 3.7 | 1.1 | So these twelve A's stand in the same order in both columns. |  |
| 5:11.20 | 9336 | 3.0 | 0.6 | Row fourteen is the third row that starts with A. |  |
| 5:14.87 | 9446 | 5.3 | 1.2 | So our A is the third A in the last column, and that one is at the end of row five. |  |
| 5:21.40 | 9642 | 3.4 | 2.1 | We have found the right row without seeing the middle of the table. |  |
| 5:26.97 | 9809 | 1.2 | 1.0 | Now try the next one yourself. |  |
| 5:29.17 | 9875 | 4.0 | 1.0 | Row five starts with a space, and it is the fifth row that does. |  |
| 5:34.13 | 10024 | 3.1 | 3.7 | So which space in the last column is ours? |  |
| 5:40.87 | 10226 | 2.3 | 1.1 | It is the fifth one, at the end of row twenty-six. |  |
| 5:44.23 | 10327 | 6.6 | 0.5 | And row twenty-six starts with a B, so our text goes on with a B. |  |
| 5:51.37 | 10541 | 9.5 | 0.9 | Let's turn the table on its side, so that the first column runs along the top and the last column along the bottom, with every row standing upright. |  |
| 6:01.77 | 10853 | 5.0 | 0.8 | Now we can draw a line from each letter at the top to that very same letter at the bottom. |  |
| 6:07.53 | 11026 | 6.0 | 0.8 | To read the text, follow a line down, write the letter, and go straight up to the next one. |  |
| 6:14.33 | 11230 | 3.9 | 7.3 | After thirty-three steps, every letter is back in its place. |  |

## 6. Why it’s slow (6:23.23 to 7:17.90)

### Slow: 6:23.23 to 7:17.90, frames 11497 to 13136

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 6:25.53 | 11566 | 5.4 | 0.6 | In memory, all these lines are kept in one long list, with an entry for every row. |  |
| 6:31.60 | 11748 | 9.1 | 0.7 | The entry for row five holds the letter at its end, which is our A, and the number twenty-six, because that is the row to visit next. |  |
| 6:41.33 | 12040 | 4.1 | 0.9 | In a large file, one block can have nine hundred thousand rows. |  |
| 6:46.27 | 12188 | 6.4 | 0.1 | A list of that size doesn't fit into the fastest memory of a processor, and the trail jumps all over it. |  |
| 6:52.83 | 12385 | 4.2 | 0.7 | On our desktop computer, one jump took about sixty clock cycles. |  |
| 6:57.73 | 12532 | 4.5 | 0.8 | A processor can often hide a delay like that by starting the next piece of work early. |  |
| 7:03.07 | 12692 | 5.6 | 0.6 | But here, the number of the next row is inside the entry that the processor is still waiting for. |  |
| 7:09.30 | 12879 | 2.9 | 0.8 | So a single walk can't start its next step early. |  |
| 7:13.00 | 12990 | 2.8 | 4.4 | What we can do is give it fewer steps. |  |

## 7. Rows that travel together (7:17.90 to 8:47.13)

### Together: 7:17.90 to 8:47.13, frames 13137 to 15813

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 7:20.20 | 13206 | 2.9 | 0.9 | There is a run of six N's in the last column. |  |
| 7:24.00 | 13320 | 6.6 | 0.8 | Equal letters keep their order, so the same six N's also stand side by side in the first column. |  |
| 7:31.33 | 13540 | 4.1 | 0.7 | Their six lines all go the same way, and we can draw them as one ribbon. |  |
| 7:36.20 | 13686 | 1.4 | 0.8 | Would that work for the A's too? |  |
| 7:38.33 | 13750 | 2.5 | 0.6 | In the first column, all twelve stand together. |  |
| 7:41.50 | 13845 | 5.3 | 0.6 | But in the last column, they are in three groups, of three, three and six. |  |
| 7:47.43 | 14023 | 4.0 | 0.2 | Each group stays together, but the groups come from different places. |  |
| 7:51.67 | 14150 | 5.2 | 2.4 | So the A's need three ribbons, one for each run in the last column. |  |
| 7:59.23 | 14377 | 5.4 | 0.2 | A ribbon helps most when the run is long, because one ribbon takes the place of many lines. |  |
| 8:04.87 | 14546 | 3.7 | 0.2 | So mibz2 makes ribbons only from long runs. |  |
| 8:08.73 | 14662 | 3.6 | 0.4 | In this small example, three letters are enough. |  |
| 8:12.67 | 14780 | 2.2 | 0.9 | In a real file, it takes seventeen. |  |
| 8:15.77 | 14873 | 3.9 | 0.6 | The rows that end in a short run are kept as they are. | Rows that end in a short run are kept. |
| 8:20.23 | 15007 | 2.8 | 1.2 | We'll colour them gold, and call them the kept rows. |  |
| 8:24.23 | 15127 | 3.9 | 0.7 | Row fourteen would be kept in any case, because the text starts there. |  |
| 8:28.87 | 15266 | 2.7 | 0.7 | In our example, there are six gold rows. |  |
| 8:32.20 | 15366 | 3.0 | 0.9 | This is a real block, from a large file of Wikidata. |  |
| 8:36.10 | 15483 | 5.2 | 1.0 | Nine out of ten of its rows are in long runs, so only one row in ten is gold. |  |
| 8:42.27 | 15668 | 2.8 | 4.4 | Could we walk through this block and stop only at the gold rows? |  |

## 8. First return (8:47.13 to 10:15.13)

### FirstReturn: 8:47.13 to 10:15.13, frames 15814 to 18453

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 8:49.43 | 15883 | 2.0 | 1.0 | Let's go back to our small text. |  |
| 8:52.37 | 15971 | 3.8 | 0.6 | Start at row fourteen, which is gold, and take ordinary steps. |  |
| 8:56.80 | 16104 | 8.3 | 0.9 | We write the letter A, a space, the word banana and a comma, and then we arrive at row two, which is gold again. |  |
| 9:06.03 | 16381 | 7.3 | 2.3 | That is the first time we have returned to a gold row, so these nine letters are called the first-return word of row fourteen. | A first-return word: from one gold row to the next. |
| 9:15.63 | 16669 | 7.7 | 0.4 | If we knew this word in advance, and we knew that it leads to row two, we could write all nine letters at once and go straight there. |  |
| 9:23.80 | 16914 | 7.5 | 0.6 | The text would be the same, and we would be standing in the same row, but we would have made one hop in place of nine steps. |  |
| 9:31.97 | 17159 | 2.7 | 0.6 | Row two has a first-return word as well. |  |
| 9:35.33 | 17260 | 5.8 | 1.1 | What it writes is a single space, and then we are at row thirteen, which is gold too. |  |
| 9:42.23 | 17467 | 4.2 | 0.8 | So a first-return word doesn't have to be a word in the usual sense. |  |
| 9:47.27 | 17618 | 4.2 | 0.8 | It is whatever the walk writes between one gold row and the next. |  |
| 9:52.23 | 17767 | 7.6 | 3.0 | Each of the six gold rows has its own first-return word, and one after another, they make up the whole text. |  |
| 10:02.83 | 18085 | 4.1 | 1.5 | But we found these words by walking, and walking is what we want to avoid. |  |
| 10:08.50 | 18255 | 4.7 | 4.2 | mibz2 has to find them in another way, before it has read any of the text. |  |

## 9. The joins (10:15.13 to 11:54.07)

### Joining: 10:15.13 to 11:54.07, frames 18454 to 21421

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 10:17.43 | 18523 | 1.6 | 0.9 | It can do that with the ribbons. |  |
| 10:19.90 | 18597 | 4.3 | 0.8 | Look at the last six rows, which end in A and start with N. |  |
| 10:25.03 | 18751 | 7.0 | 0.9 | When a walk comes down to one of these A's, it writes the A, goes straight up, and finds an N. |  |
| 10:32.90 | 18987 | 3.3 | 0.7 | None of these rows is gold, so it never has to stop here. |  |
| 10:36.93 | 19108 | 4.0 | 0.6 | Every walk that comes this way writes an A and then an N. |  |
| 10:41.53 | 19246 | 2.7 | 1.4 | So we don't need to visit these rows one by one. |  |
| 10:45.63 | 19369 | 9.1 | 1.1 | mibz2 takes the ribbon that comes in with the A's and the ribbon that goes out with the N's, and joins them into one ribbon that writes both letters. |  |
| 10:55.90 | 19677 | 5.0 | 2.8 | Six rows are gone, and in six places in the text, two steps have become one. | One join: in six places, two steps have become one. |
| 11:03.73 | 19912 | 1.7 | 0.7 | Now look at the next three rows. |  |
| 11:06.10 | 19983 | 2.8 | 0.9 | They end in a space and start with B. |  |
| 11:09.73 | 20092 | 1.6 | 2.2 | What will this join write? |  |
| 11:13.47 | 20204 | 4.9 | 0.8 | It writes a space and then a B, and three more rows are gone. |  |
| 11:19.13 | 20374 | 2.5 | 0.6 | At the next three rows, something is different. |  |
| 11:22.27 | 20468 | 4.7 | 0.7 | The ribbon that comes in is three rows wide, and it writes a space and a B. |  |
| 11:27.63 | 20629 | 3.2 | 0.5 | But the ribbon that goes out is six rows wide. |  |
| 11:31.33 | 20740 | 9.7 | 0.5 | It writes an A and an N, and that pair appears six times in our text, three times after a B and three times after an N. |  |
| 11:41.57 | 21047 | 2.3 | 0.8 | Only the three after a B belong here. |  |
| 11:44.63 | 21139 | 7.5 | 4.2 | So mibz2 cuts the wide ribbon, joins the half that belongs here, and leaves the other half for later. |  |

## 10. The words are ready (11:54.07 to 12:52.20)

### Ready: 11:54.07 to 12:52.20, frames 21422 to 23165

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 11:56.37 | 21491 | 4.7 | 11.7 | From here on, mibz2 repeats these moves, and you can watch the words grow. |  |
| 12:12.77 | 21983 | 3.8 | 0.7 | After fourteen joins, only the six gold rows are left. |  |
| 12:17.27 | 22118 | 5.1 | 0.5 | Each one has its first-return word, and the number of the gold row that comes next. |  |
| 12:22.87 | 22286 | 7.7 | 1.4 | A ribbon is a single entry in memory, however wide it is, so a join costs about the same for six rows as for six thousand. |  |
| 12:31.97 | 22559 | 7.4 | 2.3 | In the Wikidata block, one join removes about seventy rows on average, and so it takes the place of about seventy steps. |  |
| 12:41.67 | 22850 | 2.2 | 0.8 | This method is called first-return induction. | This method is called first-return induction. |
| 12:44.67 | 22940 | 6.0 | 3.8 | A mathematical model of it has been proved correct with Lean, which is a program that checks proofs. |  |

## 11. Six hops (12:52.20 to 13:58.30)

### Hops: 12:52.20 to 13:58.30, frames 23166 to 25148

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 12:54.50 | 23235 | 1.7 | 0.9 | Now we can read the text. |  |
| 12:57.10 | 23313 | 1.4 | 0.9 | The rule is the same as before. |  |
| 12:59.40 | 23382 | 5.0 | 0.4 | Start at row fourteen, follow the line down, and write what you find there. |  |
| 13:04.83 | 23545 | 4.4 | 1.1 | This time it is a whole first-return word, and it brings us to row two. |  |
| 13:10.33 | 23710 | 1.4 | 5.2 | That was one hop. |  |
| 13:16.90 | 23907 | 3.6 | 0.9 | The sixth word is the count that bzip2 wrote at the beginning. |  |
| 13:21.37 | 24041 | 6.5 | 0.4 | It says that two more exclamation marks belong here, so we put them back, and the text is complete. |  |
| 13:28.27 | 24248 | 5.4 | 0.7 | We needed thirty-three steps before, and now it was fourteen joins and six hops. |  |
| 13:34.37 | 24431 | 6.5 | 0.6 | In the Wikidata block, eleven thousand joins turn almost nine hundred thousand steps into ninety thousand hops. | 11,215 joins turn 899,931 steps into 89,874 hops. |
| 13:41.47 | 24644 | 2.3 | 1.0 | Each of those hops can still mean a wait. |  |
| 13:44.73 | 24742 | 7.1 | 0.5 | So mibz2 sets off from twelve gold rows at once, and while one walk is waiting, the others move on. |  |
| 13:52.33 | 24970 | 4.1 | 4.2 | When all of them are done, it puts their pieces in the right order. |  |

## 12. Why not ten times faster? (13:58.30 to 15:05.40)

### Save: 13:58.30 to 15:05.40, frames 25149 to 27161

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 14:00.60 | 25218 | 4.2 | 0.9 | With ten times fewer steps, is mibz2 ten times faster? |  |
| 14:05.67 | 25370 | 3.4 | 0.7 | No, because the walk is only one part of the work. |  |
| 14:09.83 | 25495 | 4.1 | 0.7 | This bar shows how one thread spends its time on the Wikidata file. |  |
| 14:14.63 | 25639 | 5.5 | 0.9 | The codes have to be unpacked first, and at the end, the result has to be checked. |  |
| 14:21.07 | 25832 | 2.2 | 0.9 | The joins don't make any of that shorter. |  |
| 14:24.13 | 25924 | 7.3 | 3.0 | And preparing and making the joins takes time as well, even a little more than following the hops and writing out the words. |  |
| 14:34.43 | 26233 | 1.4 | 1.1 | So it depends on the file. |  |
| 14:36.93 | 26308 | 4.3 | 0.9 | Wikidata has many long runs, so the joins are worth their time. |  |
| 14:42.13 | 26464 | 8.1 | 0.9 | In ordinary written text, far more of the rows are in short runs, and there the joins would cost more than they save. |  |
| 14:51.17 | 26735 | 8.3 | 1.0 | In that case mibz2 visits every row after all, but it walks from thirty-two rows at once, so that the waits overlap. |  |
| 15:00.50 | 27015 | 3.2 | 4.0 | It makes this choice for you, block by block. |  |

## 13. Three ways to call it (15:05.40 to 16:46.47)

### Calls: 15:05.40 to 16:46.47, frames 27162 to 30193

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 15:07.70 | 27231 | 2.6 | 0.7 | What you do choose is how to hand over the file. |  |
| 15:10.97 | 27329 | 6.4 | 0.6 | A large file has many blocks, and several threads can share them, once they know where each block starts. |  |
| 15:18.00 | 27540 | 6.2 | 0.5 | We'll compare three of mibz2's calls, which are the parallel reader, the in-memory reader, and decode parallel. |  |
| 15:24.73 | 27742 | 4.7 | 0.7 | The parallel reader is made for a stream, where the file arrives piece by piece. |  |
| 15:30.10 | 27903 | 5.8 | 0.5 | The letters in a block are stored as codes of different lengths, and nothing marks where one ends. |  |
| 15:36.40 | 28092 | 3.0 | 0.5 | You have to read one code to find the next. |  |
| 15:39.97 | 28199 | 5.7 | 0.5 | In this call, a single thread reads through the codes of every block, one after another. |  |
| 15:46.17 | 28385 | 5.1 | 0.8 | That way it knows exactly where each block ends, and it hands the blocks to the other threads. |  |
| 15:52.07 | 28562 | 4.3 | 0.8 | More threads help until all of them are waiting for that one. |  |
| 15:57.17 | 28715 | 6.6 | 2.4 | On our ten-core computer, that happened at about eight threads, with a little under six gigabytes of text a second. |  |
| 16:06.20 | 28986 | 5.1 | 0.8 | The in-memory reader is made for a compressed file that is already in memory as a whole. |  |
| 16:12.13 | 29164 | 9.8 | 0.7 | Every block begins with the same mark, so all the threads can search for those marks at the same time, and then each one reads its own blocks. |  |
| 16:22.67 | 29480 | 1.8 | 1.5 | Nobody has to wait for a single reader. |  |
| 16:25.97 | 29579 | 6.4 | 0.7 | mibz2 does this on Linux, with an Intel or AMD processor that has, as a rule, at least eight cores. | On Linux, with an Intel or AMD processor and, as a rule, at least eight cores. |
| 16:33.10 | 29793 | 2.4 | 0.8 | Elsewhere, this call works like the first one. |  |
| 16:36.30 | 29889 | 7.3 | 5.2 | On our computer, with ten threads, it reached nearly eight gigabytes a second, and then all ten cores were busy. |  |

## 14. Choosing a call (16:46.47 to 17:38.60)

### Choose: 16:46.47 to 17:38.60, frames 30194 to 31757

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 16:48.77 | 30263 | 6.6 | 0.9 | Both of these readers give you the text piece by piece, and they use the same few pieces of memory again and again. |  |
| 16:56.20 | 30486 | 4.5 | 0.7 | The third call, decode parallel, gives you the whole text in one piece. |  |
| 17:01.37 | 30641 | 5.8 | 0.6 | For that it needs new memory for the whole text, and preparing new memory takes time. |  |
| 17:07.80 | 30834 | 5.3 | 0.5 | It ran at about six gigabytes a second, and nothing comes back until everything is done. | About 6 GB/s, and nothing until the end. |
| 17:13.63 | 31009 | 3.6 | 0.2 | So if your file arrives as a stream, use the parallel reader. |  |
| 17:17.43 | 31123 | 4.2 | 0.7 | If the whole file is already in memory, use the in-memory reader. |  |
| 17:22.37 | 31271 | 4.5 | 0.9 | And if it is in memory and you need the whole text at once, use decode parallel. |  |
| 17:27.70 | 31431 | 1.1 | 1.4 | These speeds are for Wikidata. |  |
| 17:30.17 | 31505 | 4.9 | 5.8 | Ordinary written text is several times slower, so do measure with your own files. |  |

## 15. Fewer steps (17:38.60 to 18:08.63)

### Less: 17:38.60 to 18:08.63, frames 31758 to 32658

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 17:40.90 | 31827 | 10.0 | 1.4 | So bzip2 sorts the rotations of a text to bring equal letters together, and an ordinary decoder has to find its way back one letter at a time. |  |
| 17:52.30 | 32169 | 8.4 | 0.7 | mibz2 looks for the rows that travel together, and joins their ribbons until it knows everything that is written between one gold row and the next. |  |
| 18:01.40 | 32442 | 4.1 | 3.1 | Where runs are long, that leaves far fewer steps to wait for. | Far fewer steps to wait for. |
