# Narration script

The film is 10:51.20 long: 19536 frames at 30 a second. The picture is cut to a recording of these lines. A line starts at
its time and is spoken for so many seconds; then the narrator is silent for as long as the next column says, while
the viewer looks. Times are minutes, seconds and hundredths, each the time of a frame, and frames count from 0.

[`narration.srt`](narration.srt) has the same lines and times for a program to read. Both are written by the film
itself, `cargo run --release --bin words script` and `words srt`, and a test compares them with it.

## 1. The promise (0:00.00 to 0:43.40)

### Promise: 0:00.00 to 0:43.40, frames 0 to 1301

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 0:00.30 | 9 | 4.3 | 0.9 | bzip2 makes files small by scrambling them first. |  |
| 0:05.50 | 165 | 12.1 | 2.8 | To get your text back, a decoder has to unscramble it, and the usual way is one letter at a time, each step waiting for the last. |  |
| 0:20.40 | 612 | 8.7 | 2.8 | mibz2 does most of that work in groups, so far fewer steps are left to wait for. |  |
| 0:31.90 | 957 | 10.0 | 1.8 | We'll see how that works, and then what it means for your program: what speed to expect, and which call to use. |  |

## 2. Why scramble a text? (0:43.40 to 2:18.30)

### Sort: 0:43.40 to 2:18.30, frames 1302 to 4148

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 0:43.70 | 1311 | 8.7 | 1.3 | Here is our text. The long repeat at the end is shortened first, to four letters and a count. |  |
| 0:53.70 | 1611 | 8.2 | 1.3 | Now write the text out again and again, each time moving the first letter round to the end. |  |
| 1:03.20 | 1896 | 4.3 | 2.8 | Then sort the rows, like words in a dictionary. |  |
| 1:10.30 | 2109 | 13.4 | 2.8 | Look at the rows that begin with n. In this text, an n always follows an a. And because each row wraps around, that a is at the far end. |  |
| 1:26.50 | 2595 | 11.7 | 2.3 | So the sort has gathered six a's in the last column. bzip2 keeps only that column, and the number of the row we started from. | Store only the last column, and the number 14. |
| 1:40.50 | 3015 | 6.1 | 1.8 | This is cheap to store, because the same few letters keep coming back. | Runs of equal letters pack into 66 bits. |
| 1:48.40 | 3252 | 8.2 | 1.3 | To read it back, bzip2 keeps a list of letters, with the most recent at the front. |  |
| 1:57.90 | 3537 | 8.2 | 2.8 | Each code names a place in that list. The letter there is written, and moves to the front. |  |
| 2:08.90 | 3867 | 7.4 | 2.3 | That gives us the column again. It has all the right letters, in the wrong order. |  |

## 3. Why is unscrambling slow? (2:18.30 to 3:40.90)

### Unscramble: 2:18.30 to 3:40.90, frames 4149 to 6626

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 2:18.60 | 4158 | 6.1 | 0.9 | To put them in order, we need to know which letter follows which. |  |
| 2:25.60 | 4368 | 7.8 | 1.8 | Sort the column, and we have the first letter of every row, as well as the last. |  |
| 2:35.20 | 4656 | 8.7 | 1.8 | Equal letters keep their order, so we can link each letter at the top to the same letter below. | Equal letters keep their order. |
| 2:45.70 | 4971 | 6.1 | 1.3 | Now start at row fourteen. Follow its line down, and write the letter. |  |
| 2:53.10 | 5193 | 7.4 | 3.3 | Straight above is the letter that comes next. So go up, and follow that line down. |  |
| 3:03.80 | 5514 | 3.4 | 5.3 | Keep going, and the text comes back. | 33 steps write all 33 bytes, in order. |
| 3:12.50 | 5775 | 6.9 | 1.3 | But the number of the next row is stored in the row we are visiting. |  |
| 3:20.70 | 6021 | 9.5 | 1.8 | Until that arrives from memory, we don't know where to go. So every step has to wait for the one before. | Each step waits for the one before. |
| 3:32.00 | 6360 | 6.9 | 2.3 | A real block can have nine hundred thousand rows. That is a lot of waiting. |  |

## 4. Rows that travel together (3:40.90 to 4:42.40)

### Together: 3:40.90 to 4:42.40, frames 6627 to 8471

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 3:41.20 | 6636 | 10.4 | 1.8 | Must we really take every step? Look again at the six n's. They start side by side, and they land side by side. |  |
| 3:53.40 | 7002 | 3.9 | 2.8 | So we can treat them as one ribbon. |  |
| 4:00.10 | 7203 | 11.3 | 2.3 | Joining a ribbon to the next one costs the same, whether it is six rows wide or six thousand. Everything that follows depends on that. | One join, whatever the width. |
| 4:13.70 | 7611 | 9.5 | 1.3 | It only pays when the ribbon is wide. So where a run of letters is short, we leave its rows alone. |  |
| 4:24.50 | 7935 | 6.1 | 2.3 | Those are the gold ones, along with the row where the text starts. | Long runs become ribbons. Rows of short runs are kept. |
| 4:32.90 | 8187 | 6.5 | 3.3 | In this real block, a few wide ribbons hold nine tenths of the rows. | In a real block, 6.7% of the runs hold 90% of the rows. |

## 5. First return (4:42.40 to 5:31.10)

### FirstReturn: 4:42.40 to 5:31.10, frames 8472 to 9932

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 4:42.70 | 8481 | 7.4 | 2.8 | Start at a gold row, and read until you first come back to a gold row. |  |
| 4:52.90 | 8787 | 4.3 | 2.3 | That stretch of text is called a return word. | A return word: from one kept row to the next. |
| 4:59.50 | 8985 | 6.1 | 2.3 | Six gold rows give six words, and together they make the whole text. |  |
| 5:07.90 | 9237 | 5.2 | 1.3 | With those words, we could cross the text in six hops. |  |
| 5:14.40 | 9432 | 8.2 | 1.3 | But the decoder doesn't have the text yet, so it has to build the words from the ribbons. |  |
| 5:23.90 | 9717 | 5.2 | 2.3 | Each word gets a place of its own, on the left. |  |

## 6. The joins (5:31.10 to 7:12.70)

### Joining: 5:31.10 to 7:12.70, frames 9933 to 12980

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 5:31.40 | 9942 | 11.7 | 1.3 | Take the last six rows. They end in a, and begin with n. So in the text, each of these a's is followed by an n. |  |
| 5:44.40 | 10332 | 7.4 | 3.3 | That means we can pick up all six a's, and set them down on their n's. |  |
| 5:55.10 | 10653 | 4.7 | 2.3 | One move, and six steps of the walk are gone. | One join. Six places in the text. |
| 6:02.10 | 10863 | 5.6 | 2.8 | The same again. Each of these spaces is followed by a b. |  |
| 6:10.50 | 11115 | 4.7 | 1.8 | Now three rows meet a ribbon that is six wide. |  |
| 6:17.00 | 11310 | 7.4 | 2.3 | Only half of it belongs to them, so we cut the ribbon, and join that half. |  |
| 6:26.70 | 11601 | 10.4 | 2.3 | The text shows why. The letters a, n appear together six times: three times after a b, and three times after an n. |  |
| 6:39.40 | 11982 | 5.6 | 7.3 | From here on, it's the same few moves. Watch the words grow. |  |
| 6:52.30 | 12369 | 6.5 | 2.8 | The chart shows how many rows each join moved. Every join cost the same. |  |
| 7:01.60 | 12648 | 9.1 | 2.3 | Fourteen joins, and only the gold rows are left, each with its word. This is our map of the text. | 14 joins make this map: six hops, not 33. |

## 7. What did we gain? (7:12.70 to 8:47.10)

### Gain: 7:12.70 to 8:47.10, frames 12981 to 15812

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 7:13.00 | 12990 | 8.7 | 2.3 | Lay one word back on the text, and it is exactly the stretch the old walk would have written. |  |
| 7:24.00 | 13320 | 3.0 | 3.3 | The others fill in the rest. |  |
| 7:30.30 | 13509 | 2.6 | 2.8 | This is called first-return induction. | This method is called first-return induction. |
| 7:35.70 | 13671 | 9.5 | 1.3 | Now we take the walk again, by the same rule. But this time, each line has a whole word on it. |  |
| 7:46.50 | 13995 | 3.4 | 4.3 | Six hops, and the text is whole. |  |
| 7:54.20 | 14226 | 5.2 | 2.8 | It took fourteen joins, and then six waits instead of thirty-three. | The same bytes, by another path: 14 joins, then six waits instead of 33. |
| 8:02.20 | 14466 | 7.8 | 2.8 | On the real block, eleven thousand joins turn nine hundred thousand steps into about ninety thousand hops. | Here 11,215 joins turn 899,931 steps into 89,874 hops. |
| 8:12.80 | 14784 | 13.0 | 2.8 | That's a tenth of the steps, but it isn't ten times faster. Building the map takes time too, and the rest of the decoding is still there to do. |  |
| 8:28.60 | 15258 | 6.5 | 1.3 | So the data matters. Long runs, as in this Wikidata file, repay the cost. |  |
| 8:36.40 | 15492 | 8.7 | 2.3 | Where runs are short, as in prose, mibz2 visits every row instead, in many places at once. |  |

## 8. Which call should you use? (8:47.10 to 10:31.90)

### Calls: 8:47.10 to 10:31.90, frames 15813 to 18956

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 8:47.40 | 15822 | 10.4 | 1.8 | Now, your program. A large file has many blocks, so threads can share them. There are three ways to hand the file over. |  |
| 8:59.60 | 16188 | 10.4 | 1.8 | If your data arrives as a stream, use the parallel reader. One thread reads ahead, in order, and the others do the rest. |  |
| 9:11.80 | 16554 | 11.7 | 2.8 | More threads help until they catch up with that one. On a ten-core desktop, that was at about eight threads, and nearly six gigabytes a second. |  |
| 9:26.30 | 16989 | 9.1 | 1.8 | If the whole file is already in memory, use the in-memory reader. The threads can find the blocks for themselves. |  |
| 9:37.20 | 17316 | 6.1 | 2.8 | That kept all ten cores busy, and reached nearly eight gigabytes a second. |  |
| 9:46.10 | 17583 | 9.5 | 1.3 | Both hand you the output a piece at a time. If you need it all in one piece, use decode parallel. |  |
| 9:56.90 | 17907 | 10.8 | 2.3 | It needs memory for the entire result, and you wait until all of it is done. That ran at roughly six gigabytes a second. |  |
| 10:10.00 | 18300 | 7.8 | 1.8 | These speeds are for highly repetitive data. Prose is several times slower, so measure with your own. |  |
| 10:19.60 | 18588 | 4.3 | 8.3 | What you have tells you which one to use. |  |

## 9. Less to wait for (10:31.90 to 10:51.20)

### Less: 10:31.90 to 10:51.20, frames 18957 to 19535

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 10:32.20 | 18966 | 7.8 | 1.3 | bzip2 scrambles a text to make it small. The usual way back waits at every row. |  |
| 10:41.30 | 19239 | 6.9 | 3.0 | Join the rows that travel together, and there is much less left to wait for. | Join what travels together, and wait for less. |
