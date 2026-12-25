# Narration script

The film is 20:46.97 long: 37409 frames at 30 a second. The picture is cut to a recording of these lines. A line starts at
its time and is spoken for so many seconds; then the narrator is silent for as long as the next column says, while
the viewer looks. Times are minutes, seconds and hundredths, each the time of a frame, and frames count from 0.

[`narration.srt`](narration.srt) has the same lines and times for a program to read. Both are written by the film
itself, `cargo run --release --bin words script` and `words srt`, and a test compares them with it.

## 1. The promise (0:00.00 to 0:54.20)

### Promise: 0:00.00 to 0:54.20, frames 0 to 1625

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 0:00.60 | 18 | 10.7 | 0.8 | When bzip2 compresses a file, it puts the letters in a different order, so that equal letters end up side by side, where they pack into very little space. |  |
| 0:12.13 | 364 | 3.9 | 0.6 | To get the file back, a decoder has to undo that shuffle. |  |
| 0:16.67 | 500 | 8.4 | 0.4 | The ordinary way is to follow a trail from one letter to the next, and only when you have found one letter do you learn where the next one is. |  |
| 0:25.47 | 764 | 5.0 | 2.9 | For this little text, that takes thirty-three steps, each waiting for the one before. |  |
| 0:33.30 | 999 | 1.4 | 0.6 | mibz2 is a faster decoder. |  |
| 0:35.30 | 1059 | 4.7 | 0.9 | It finds steps that always go the same way, and joins them together before it sets off. |  |
| 0:40.83 | 1225 | 2.4 | 2.3 | Then six hops are enough for the same text. |  |
| 0:45.53 | 1366 | 7.2 | 4.8 | We'll see how that is possible, which files it helps with, and which of mibz2's calls suits your own program. |  |

## 2. Sorting the rotations (0:54.20 to 2:27.17)

### Sort: 0:54.20 to 2:27.17, frames 1626 to 4414

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 0:57.47 | 1724 | 3.9 | 0.8 | bzip2 cuts a large file into blocks, and packs each block separately. |  |
| 1:02.23 | 1867 | 3.6 | 1.6 | This little text is a block of its own, and we'll use it all the way through. |  |
| 1:07.43 | 2023 | 1.8 | 0.8 | bzip2 begins by shortening long repeats. |  |
| 1:10.07 | 2102 | 5.9 | 0.7 | It keeps four of these six exclamation marks, and then writes a count to say that there are two more. |  |
| 1:16.67 | 2300 | 2.4 | 0.6 | We'll meet that count again at the very end. |  |
| 1:19.70 | 2391 | 1.5 | 0.6 | Next, picture a square table. |  |
| 1:21.83 | 2455 | 2.1 | 0.3 | The first row is the text itself. |  |
| 1:24.20 | 2526 | 4.2 | 0.7 | For the second row, take the first letter off the front and put it at the back. |  |
| 1:29.13 | 2674 | 3.5 | 0.8 | Go on like this until every letter has had its turn at the front. |  |
| 1:33.43 | 2803 | 1.8 | 1.4 | These rows are called rotations. |  |
| 1:36.63 | 2899 | 4.1 | 0.8 | Then bzip2 sorts the rows, like words in a dictionary. |  |
| 1:41.53 | 3046 | 5.1 | 0.7 | The rows are numbered from zero, and our original text has ended up as row number fourteen. |  |
| 1:47.33 | 3220 | 2.2 | 0.7 | Now look at the six rows that start with N. |  |
| 1:50.23 | 3307 | 9.7 | 0.6 | In a rotation, the letter at the back is the one that came just before the front, and in the word banana, there is an A before every N. |  |
| 2:00.53 | 3616 | 7.1 | 1.8 | So all six rows end in A, and in the last column, those six A's stand side by side. |  |
| 2:09.43 | 3883 | 2.7 | 0.5 | That is why bzip2 sorts the rows. |  |
| 2:12.60 | 3978 | 5.4 | 1.7 | It collects equal letters in the last column, and this is called the Burrows-Wheeler transform. | This is called the Burrows-Wheeler transform. |
| 2:19.73 | 4192 | 5.7 | 4.0 | bzip2 needs only the last column and the row number fourteen, so it never writes out the whole table. |  |

## 3. Packing the last column (2:27.17 to 3:41.63)

### Pack: 2:27.17 to 3:41.63, frames 4415 to 6648

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 2:29.47 | 4484 | 5.0 | 0.9 | The last column is easy to pack, because the same few letters keep coming back. |  |
| 2:35.43 | 4663 | 5.2 | 0.9 | bzip2 keeps a list of the letters in use, and it stores each letter's place in that list. |  |
| 2:41.53 | 4846 | 6.1 | 0.6 | Whenever a letter is used, it moves to the front, so a letter that was used a moment ago has a small number. |  |
| 2:48.20 | 5046 | 4.4 | 0.8 | The decoder keeps the same list, so it can turn the numbers back into letters. |  |
| 2:53.40 | 5202 | 5.9 | 0.5 | Counting from zero, the first number is two, and in place two there is an exclamation mark. |  |
| 2:59.80 | 5394 | 6.6 | 0.7 | So the decoder writes an exclamation mark at the start of the last column, and moves it to the front of the list. |  |
| 3:07.17 | 5615 | 1.2 | 0.8 | The next number is three. |  |
| 3:09.13 | 5674 | 2.2 | 0.8 | Look at the punctuation mark in place three. |  |
| 3:12.10 | 5763 | 1.8 | 2.6 | Where will it go once we've written it? |  |
| 3:16.43 | 5893 | 1.1 | 0.7 | Straight to the front. |  |
| 3:18.23 | 5947 | 4.2 | 0.4 | So if we need the same mark again, we already know where to find it. |  |
| 3:22.90 | 6087 | 4.5 | 0.3 | When a letter repeats, bzip2 only stores how many more of it there are. |  |
| 3:27.63 | 6229 | 3.2 | 0.9 | So a run of six N's takes up hardly any space. |  |
| 3:31.70 | 6351 | 3.4 | 0.9 | At the end, the decoder has the whole last column again. |  |
| 3:36.07 | 6482 | 4.1 | 3.8 | All the right letters are there, but not in the order of the text. |  |

## 4. What comes next? (3:41.63 to 4:58.60)

### Next: 3:41.63 to 4:58.60, frames 6649 to 8957

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 3:43.93 | 6718 | 2.1 | 0.8 | How can the decoder get the text back? |  |
| 3:46.90 | 6807 | 1.4 | 1.4 | It knows that the text is row fourteen. |  |
| 3:49.70 | 6891 | 2.6 | 1.0 | Let's cheat for a moment, and look at the whole table. |  |
| 3:53.27 | 6998 | 4.8 | 0.6 | Row fourteen starts with an A, so the first letter of the text is an A. |  |
| 3:58.67 | 7160 | 0.9 | 0.9 | What comes next? |  |
| 4:00.47 | 7214 | 3.8 | 0.9 | Take that first letter, and put it at the back, as we did before. |  |
| 4:05.10 | 7353 | 2.6 | 0.9 | Now the second letter of the text is at the front. |  |
| 4:08.57 | 7457 | 4.6 | 0.5 | We have seen this rotation already, because every rotation is somewhere in the table. |  |
| 4:13.70 | 7611 | 1.4 | 1.3 | This one is row five. |  |
| 4:16.40 | 7692 | 3.8 | 0.6 | It ends in the A that we have just read, and it starts with a space. |  |
| 4:20.87 | 7826 | 3.4 | 1.8 | So the second letter of the text is a space. |  |
| 4:26.10 | 7983 | 1.2 | 0.8 | That is the whole trick. |  |
| 4:28.10 | 8043 | 6.3 | 0.6 | Find the row where our letter is at the back, and the next letter of the text is at the front of that same row. |  |
| 4:35.03 | 8251 | 2.7 | 0.7 | But the decoder doesn't have the whole table. |  |
| 4:38.43 | 8353 | 1.8 | 0.8 | It has only the last column. |  |
| 4:40.97 | 8429 | 5.3 | 0.9 | It can work out the first column, because the first column has the same letters in sorted order. |  |
| 4:47.17 | 8615 | 1.8 | 0.7 | Everything in between is gone. |  |
| 4:49.67 | 8690 | 2.8 | 0.8 | And in the last column, there are twelve A's. |  |
| 4:53.33 | 8800 | 1.8 | 5.8 | Which of them is ours? |  |

## 5. Finding the right letter (4:58.60 to 6:33.47)

### Which: 4:58.60 to 6:33.47, frames 8958 to 11803

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 5:00.90 | 9027 | 2.6 | 0.6 | Look at the twelve rows that start with A. |  |
| 5:04.03 | 9121 | 4.6 | 0.8 | They all have the same first letter, so it is the rest of the row that decides their order. |  |
| 5:09.47 | 9284 | 2.1 | 0.9 | Now move the A of each row to the back. |  |
| 5:12.50 | 9375 | 3.4 | 0.7 | The rest of the row comes to the front, and it still decides the order. |  |
| 5:16.63 | 9499 | 3.7 | 1.1 | So these twelve A's stand in the same order in both columns. |  |
| 5:21.43 | 9643 | 3.1 | 0.6 | Row fourteen is the third row that starts with A. |  |
| 5:25.10 | 9753 | 5.3 | 1.2 | So our A is the third A in the last column, and that one is at the end of row five. |  |
| 5:31.67 | 9950 | 3.4 | 2.1 | We have found the right row without seeing the middle of the table. |  |
| 5:37.20 | 10116 | 1.2 | 1.0 | Now try the next one yourself. |  |
| 5:39.40 | 10182 | 4.0 | 1.0 | Row five starts with a space, and it is the fifth row that does. |  |
| 5:44.37 | 10331 | 3.1 | 3.7 | So which space in the last column is ours? |  |
| 5:51.10 | 10533 | 2.3 | 1.1 | It is the fifth one, at the end of row twenty-six. |  |
| 5:54.50 | 10635 | 6.6 | 0.5 | And row twenty-six starts with a B, so our text goes on with a B. |  |
| 6:01.60 | 10848 | 9.5 | 0.9 | Let's turn the table on its side, so that the first column runs along the top and the last column along the bottom, with every row standing upright. |  |
| 6:12.00 | 11160 | 5.0 | 0.8 | Now we can draw a line from each letter at the top to that very same letter at the bottom. |  |
| 6:17.77 | 11333 | 6.0 | 0.8 | To read the text, follow a line down, write the letter, and go straight up to the next one. |  |
| 6:24.57 | 11537 | 3.9 | 7.3 | After thirty-three steps, every letter is back in its place. |  |

## 6. Why it’s slow (6:33.47 to 7:28.03)

### Slow: 6:33.47 to 7:28.03, frames 11804 to 13440

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 6:35.77 | 11873 | 5.5 | 0.6 | In memory, all these lines are kept in one long list, with an entry for every row. |  |
| 6:41.87 | 12056 | 9.1 | 0.6 | The entry for row five holds the letter at its end, which is our A, and the number twenty-six, because that is the row to visit next. |  |
| 6:51.57 | 12347 | 4.1 | 0.9 | In a large file, one block can have nine hundred thousand rows. |  |
| 6:56.53 | 12496 | 6.5 | 0.5 | A list of that size doesn't fit into the fastest memory of a processor, and the trail jumps all over it. |  |
| 7:03.47 | 12704 | 3.7 | 0.7 | On our desktop computer, one jump took about sixty clock cycles. |  |
| 7:07.87 | 12836 | 4.5 | 0.8 | A processor can often hide a delay like that by starting the next piece of work early. |  |
| 7:13.20 | 12996 | 5.6 | 0.6 | But here, the number of the next row is inside the entry that the processor is still waiting for. |  |
| 7:19.43 | 13183 | 2.9 | 0.8 | So a single walk can't start its next step early. |  |
| 7:23.13 | 13294 | 2.8 | 4.4 | What we can do is give it fewer steps. |  |

## 7. Rows that travel together (7:28.03 to 8:30.67)

### Together: 7:28.03 to 8:30.67, frames 13441 to 15319

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 7:30.33 | 13510 | 1.9 | 0.8 | Look along the bottom of the diagram. |  |
| 7:33.07 | 13592 | 2.1 | 0.9 | This is the last column of our sorted table. |  |
| 7:36.03 | 13681 | 3.1 | 2.9 | Can you find six N's standing side by side? |  |
| 7:42.03 | 13861 | 1.8 | 0.8 | Follow their lines back up to the top. |  |
| 7:44.63 | 13939 | 3.5 | 0.8 | The six N's are neighbours there too, and they're in the same order. |  |
| 7:48.93 | 14068 | 3.2 | 0.6 | We can draw all six lines together as one ribbon. |  |
| 7:52.73 | 14182 | 1.2 | 0.7 | Now try the letter A. |  |
| 7:54.60 | 14238 | 2.4 | 0.8 | All twelve A's sit together at the top. |  |
| 7:57.80 | 14334 | 1.1 | 2.2 | Where do their lines land? |  |
| 8:01.03 | 14431 | 5.0 | 0.8 | At the bottom, we have three A's together, then another three, and finally six. |  |
| 8:06.87 | 14606 | 1.2 | 0.7 | So we'll need three ribbons. |  |
| 8:08.83 | 14665 | 1.5 | 0.8 | It takes work to make a ribbon. |  |
| 8:11.13 | 14734 | 3.0 | 0.9 | We want enough lines in each one to make that work worthwhile. |  |
| 8:15.07 | 14852 | 6.4 | 1.0 | For our little example, we'll make a ribbon whenever we find three or more matching characters together along the bottom. |  |
| 8:22.43 | 15073 | 1.5 | 1.3 | Six lines are still on their own. |  |
| 8:25.17 | 15155 | 3.4 | 4.4 | What happens to the rows where those lines land? |  |

## 8. Which rows do we keep? (8:30.67 to 10:07.67)

### Keep: 8:30.67 to 10:07.67, frames 15320 to 18229

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 8:32.97 | 15389 | 1.7 | 0.8 | Remember the list in memory? |  |
| 8:35.47 | 15464 | 2.2 | 0.8 | At the moment, there's an entry for every row. |  |
| 8:38.47 | 15554 | 3.9 | 0.9 | Each entry holds one letter, and the number of the row to visit next. |  |
| 8:43.27 | 15698 | 1.6 | 1.4 | What would a shorter list look like? |  |
| 8:46.27 | 15788 | 2.7 | 0.8 | Let's try a shortcut, starting at row fourteen. |  |
| 8:49.77 | 15893 | 3.2 | 0.7 | Suppose we put the first nine characters together in one entry. |  |
| 8:53.67 | 16010 | 1.9 | 0.8 | That takes us all the way to row two. |  |
| 8:56.40 | 16092 | 2.6 | 0.7 | We'd still look up row fourteen to begin the hop. |  |
| 8:59.73 | 16192 | 2.9 | 0.4 | Then we'd look up row two to start the next one. |  |
| 9:03.00 | 16290 | 5.5 | 1.0 | We could skip the eight lookups in between, because we've already got all their characters. |  |
| 9:09.50 | 16485 | 3.7 | 1.4 | A row that still has its own entry in the shorter list is called a kept row. | A kept row has its own entry in the shorter list. |
| 9:14.60 | 16638 | 1.6 | 0.7 | We'll mark those rows in gold. |  |
| 9:16.97 | 16709 | 2.5 | 0.8 | So why keep row two and skip row five? |  |
| 9:20.30 | 16809 | 1.7 | 1.2 | They both start with a space. |  |
| 9:23.20 | 16896 | 1.3 | 0.8 | Look at the bottom of row five. |  |
| 9:25.30 | 16959 | 2.1 | 0.8 | The letter A belongs to a group of three. |  |
| 9:28.20 | 17046 | 2.5 | 0.4 | That gives us a ribbon coming into row five. |  |
| 9:31.13 | 17134 | 3.2 | 0.8 | We can join it to the path out, and go straight through. |  |
| 9:35.10 | 17253 | 2.3 | 1.1 | Now look at the punctuation mark at the bottom of row two. |  |
| 9:38.53 | 17356 | 2.0 | 0.8 | There are only two of those marks together. |  |
| 9:41.30 | 17439 | 5.4 | 0.4 | A join costs about the same however many lines are in the ribbon, and for two lines it isn't worth it. |  |
| 9:47.17 | 17615 | 1.7 | 0.6 | So row two keeps its own entry. |  |
| 9:49.40 | 17682 | 5.2 | 0.7 | In our example, we keep every row where the bottom character stands alone or comes in a pair. |  |
| 9:55.27 | 17858 | 4.4 | 0.4 | The starting row always gets an entry of its own, whatever is at the bottom. |  |
| 10:00.10 | 18003 | 1.6 | 1.6 | That leaves six stops. |  |
| 10:03.27 | 18098 | 2.9 | 3.8 | Now let's see exactly what goes into the first entry. |  |

## 9. The first return (10:07.67 to 11:22.53)

### FirstReturn: 10:07.67 to 11:22.53, frames 18230 to 20475

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 10:09.97 | 18299 | 1.4 | 1.0 | Let's check that shortcut. |  |
| 10:12.30 | 18369 | 4.6 | 1.9 | Starting at row fourteen, follow the ordinary walk, one step at a time. |  |
| 10:18.83 | 18565 | 2.7 | 0.9 | Watch for the first gold row we reach after we leave. |  |
| 10:22.43 | 18673 | 1.0 | 0.6 | We've reached row two. |  |
| 10:24.07 | 18722 | 0.9 | 0.5 | Look at what we've written. |  |
| 10:25.47 | 18764 | 4.6 | 0.6 | It's the phrase "a banana", including the punctuation mark immediately after it. |  |
| 10:30.73 | 18922 | 1.6 | 0.6 | That's nine characters in all. |  |
| 10:32.97 | 18989 | 2.3 | 0.3 | This is our first return to a gold row. |  |
| 10:35.60 | 19068 | 2.9 | 1.0 | We started at fourteen and arrived at two. |  |
| 10:39.53 | 19186 | 3.2 | 0.8 | Returning just means we've reached one of the gold rows again. |  |
| 10:43.57 | 19307 | 4.5 | 0.6 | We call the piece of text we wrote on the way a first-return word. | A first-return word: the text from one gold row to the next. |
| 10:48.63 | 19459 | 3.6 | 0.5 | So the entry for row fourteen gives us two things. |  |
| 10:52.77 | 19583 | 5.7 | 0.7 | It holds the nine characters to write, and the number of the next row to visit, which is row two. |  |
| 10:59.23 | 19777 | 1.8 | 0.5 | What about the space that comes next? |  |
| 11:01.47 | 19844 | 1.4 | 2.1 | Which hop writes it? |  |
| 11:04.97 | 19949 | 3.2 | 1.4 | The hop from row two writes that space and takes us to row thirteen. |  |
| 11:09.63 | 20089 | 2.4 | 0.9 | A single space can be a whole first-return word. |  |
| 11:12.93 | 20188 | 2.9 | 1.1 | We found that first word by taking all nine steps. |  |
| 11:16.97 | 20309 | 3.7 | 4.2 | If the decoder has to do that anyway, where's the saving? |  |

## 10. Joining two ribbons (11:22.53 to 12:55.90)

### Joining: 11:22.53 to 12:55.90, frames 20476 to 23276

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 11:24.83 | 20545 | 3.0 | 0.9 | The decoder can build several pieces of text at once. |  |
| 11:28.77 | 20663 | 3.3 | 0.9 | Let's see how it does that using just the two outside columns. |  |
| 11:33.03 | 20791 | 1.9 | 0.7 | Look at the six rows on the far right. |  |
| 11:35.60 | 20868 | 1.6 | 0.6 | Each ends with the letter A. |  |
| 11:37.73 | 20932 | 4.8 | 2.7 | If we follow a line down to one of those A's, what will we write next? |  |
| 11:45.20 | 21156 | 2.5 | 0.8 | At the top of that row is the letter N. |  |
| 11:48.53 | 21256 | 1.9 | 0.9 | So we'll write the A and then the N. |  |
| 11:51.37 | 21341 | 1.5 | 0.7 | Now look at the other five rows. |  |
| 11:53.57 | 21407 | 1.8 | 0.4 | Every one of them gives us the same pair. |  |
| 11:55.73 | 21472 | 4.1 | 0.8 | We can pass straight through all six rows because none of them is a gold stop. |  |
| 12:00.63 | 21619 | 3.0 | 0.6 | One ribbon brings us in, and another takes us out. |  |
| 12:04.27 | 21728 | 1.6 | 0.5 | We can join the two ribbons. |  |
| 12:06.37 | 21791 | 2.1 | 1.3 | One join has given us six shortcuts. | One join gives six shortcuts. |
| 12:09.70 | 21891 | 1.7 | 0.6 | Each shortcut writes two letters. |  |
| 12:11.93 | 21958 | 2.1 | 0.8 | Now look at the three rows just to the left. |  |
| 12:14.83 | 22045 | 2.6 | 0.8 | They end in a space and start with the letter B. |  |
| 12:18.20 | 22146 | 1.3 | 2.5 | What will the next join write? |  |
| 12:22.00 | 22260 | 2.1 | 0.7 | A space followed by the letter B. |  |
| 12:24.80 | 22344 | 3.9 | 1.0 | Follow those three paths down to the B's, and straight up. |  |
| 12:29.63 | 22489 | 2.4 | 0.8 | They lead into the ribbon that writes the A and the N. |  |
| 12:32.83 | 22585 | 1.5 | 0.8 | That ribbon has six paths. |  |
| 12:35.10 | 22653 | 1.4 | 2.3 | How many of the six do we need? |  |
| 12:38.80 | 22764 | 0.7 | 0.9 | Only three. |  |
| 12:40.47 | 22814 | 2.0 | 0.6 | We split the wide ribbon down the middle. |  |
| 12:43.10 | 22893 | 4.0 | 0.9 | We join the three paths that line up, and leave the other three for later. |  |
| 12:48.00 | 23040 | 5.8 | 4.4 | Each of the three new paths now writes a space followed by the first three letters of banana. |  |

## 11. What goes in each entry? (12:55.90 to 14:06.37)

### Ready: 12:55.90 to 14:06.37, frames 23277 to 25390

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 12:58.20 | 23346 | 7.0 | 0.7 | Every time we join two paths, we keep the characters from both, in the order the ordinary walk would have written them. |  |
| 13:05.90 | 23577 | 3.9 | 4.8 | The three paths that we left for later are joined in the same way. |  |
| 13:14.53 | 23836 | 2.5 | 0.6 | Watch what happens when a path reaches a gold row. |  |
| 13:17.57 | 23927 | 2.7 | 5.8 | That's where one hop ends and the next begins. |  |
| 13:26.07 | 24182 | 1.6 | 0.8 | Now all six entries are ready. |  |
| 13:28.50 | 24255 | 4.1 | 0.6 | It took fourteen joins, and we never had to follow the walk to make them. |  |
| 13:33.20 | 24396 | 2.4 | 1.9 | Let's check the entry for our starting row. |  |
| 13:37.43 | 24523 | 5.0 | 0.6 | It gives us the nine characters we found earlier, and it sends us to row two. |  |
| 13:43.03 | 24691 | 2.3 | 1.3 | Both answers agree with the ordinary walk. |  |
| 13:46.60 | 24798 | 3.6 | 1.0 | This way of building a shorter walk is called first-return induction. | This method is called first-return induction. |
| 13:51.17 | 24935 | 6.0 | 0.9 | There is a mathematical proof that a join never changes what the walk writes, or where it goes next. | Joining changes neither what the walk writes nor where it goes. |
| 13:58.00 | 25140 | 2.3 | 0.7 | A program called Lean has checked that proof. |  |
| 14:01.03 | 25231 | 3.8 | 3.8 | It is about the method, and not about every line of the decoder. |  |

## 12. Six hops (14:06.37 to 14:53.60)

### Hops: 14:06.37 to 14:53.60, frames 25391 to 26807

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 14:08.67 | 25460 | 3.0 | 1.1 | Let's read our text using just the six gold rows. | Each word stands under the row it leads to. |
| 14:12.73 | 25582 | 3.5 | 0.8 | The first hop starts at row fourteen and takes us to row two. |  |
| 14:16.97 | 25709 | 1.7 | 2.9 | The second writes a single space. |  |
| 14:21.57 | 25847 | 1.8 | 3.3 | Now follow the remaining four hops. |  |
| 14:26.63 | 25999 | 4.4 | 1.4 | Watch for the count that bzip2 wrote when it shortened the exclamation marks. |  |
| 14:32.37 | 26171 | 0.8 | 0.7 | There's the count. |  |
| 14:33.87 | 26216 | 2.4 | 2.2 | It tells us to write two more exclamation marks. |  |
| 14:38.43 | 26353 | 3.2 | 0.8 | That gives us all six, and our original text is back. |  |
| 14:42.43 | 26473 | 1.9 | 0.7 | The ordinary walk took thirty-three steps. |  |
| 14:45.07 | 26552 | 2.8 | 0.7 | We did some work in advance, making fourteen joins. |  |
| 14:48.57 | 26657 | 2.5 | 4.8 | Then the walk itself took just six hops. |  |

## 13. A block from Wikidata (14:53.60 to 16:26.73)

### Real: 14:53.60 to 16:26.73, frames 26808 to 29601

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 14:55.90 | 26877 | 3.0 | 1.0 | How much of the walk can we save on a much larger block? |  |
| 14:59.87 | 26996 | 2.1 | 1.2 | This is one block from a Wikidata file. |  |
| 15:03.20 | 27096 | 2.0 | 2.3 | It has nearly nine hundred thousand rows. |  |
| 15:07.50 | 27225 | 3.3 | 2.3 | As before, gold marks the rows that keep their own entries. |  |
| 15:13.10 | 27393 | 5.0 | 0.8 | For the banana example, we made ribbons as soon as we found three matching characters together. |  |
| 15:18.97 | 27569 | 2.6 | 0.9 | We chose three so we could see the method at work. |  |
| 15:22.50 | 27675 | 3.1 | 0.3 | For real files, mibz2 asks for more. |  |
| 15:25.90 | 27777 | 4.4 | 0.8 | It only makes a ribbon where at least seventeen matching characters stand together. |  |
| 15:31.07 | 27932 | 3.6 | 0.8 | With that rule, our little example wouldn't have had any ribbons at all. |  |
| 15:35.47 | 28064 | 4.0 | 0.9 | But in this block, about nine out of every ten rows belong to ribbons. |  |
| 15:40.30 | 28209 | 2.5 | 1.3 | That leaves just one in ten as a separate stop. |  |
| 15:44.17 | 28325 | 5.3 | 0.8 | So the walk goes from nearly nine hundred thousand steps to about ninety thousand hops. |  |
| 15:50.23 | 28507 | 3.0 | 1.5 | It took about eleven thousand joins to prepare those hops. |  |
| 15:54.73 | 28642 | 4.5 | 0.8 | A single join can help thousands of paths at once when the ribbons are wide enough. |  |
| 16:00.03 | 28801 | 3.1 | 1.2 | Each hop can still leave the processor waiting for the next row. |  |
| 16:04.27 | 28928 | 2.4 | 0.8 | But a walk doesn't have to begin at the start of the text. |  |
| 16:07.40 | 29022 | 4.6 | 0.6 | It can set off from any gold row, and write a different piece of the text from there. |  |
| 16:12.63 | 29179 | 3.2 | 2.1 | So on this block, one thread takes turns with twelve walks. |  |
| 16:17.97 | 29339 | 3.5 | 0.8 | While one of them waits for a reply from memory, the others can move ahead. |  |
| 16:22.33 | 29470 | 2.9 | 3.8 | At the end, their pieces are put in the right order. |  |

## 14. Where does the time go? (16:26.73 to 17:45.47)

### Save: 16:26.73 to 17:45.47, frames 29602 to 31963

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 16:29.03 | 29671 | 4.8 | 1.0 | On the Wikidata block, the shorter walk needs about a tenth as many steps. |  |
| 16:34.80 | 29844 | 2.3 | 1.8 | Does that make the whole decoder ten times faster? |  |
| 16:38.93 | 29968 | 0.3 | 0.8 | No. |  |
| 16:40.00 | 30000 | 2.9 | 0.9 | The decoder still has to unpack the data and check the result. |  |
| 16:43.73 | 30112 | 2.5 | 0.7 | And there's a cost to building the shorter walk in the first place. |  |
| 16:46.93 | 30208 | 3.7 | 2.4 | This bar shows where one thread spent its time decoding the Wikidata file. |  |
| 16:53.07 | 30392 | 1.9 | 1.6 | Find the part where it prepares the shortcuts. |  |
| 16:56.53 | 30496 | 5.2 | 0.4 | Now compare it with the time spent following the hops and writing the text. |  |
| 17:02.13 | 30664 | 4.4 | 1.0 | On this test, preparing the shortcuts actually took a little longer than using them. |  |
| 17:07.53 | 30826 | 1.5 | 0.6 | Even so, it was worth it. |  |
| 17:09.63 | 30889 | 7.9 | 2.3 | When mibz2 first began to use this method, it decoded the Wikidata file seven to eleven percent faster, on eight threads or more. |  |
| 17:19.87 | 31196 | 1.2 | 0.8 | So when is it worth doing? |  |
| 17:21.87 | 31256 | 3.9 | 0.9 | On Wikidata, long runs let each join help many paths. |  |
| 17:26.63 | 31399 | 2.9 | 0.6 | In ordinary prose, the runs are often much shorter. |  |
| 17:30.13 | 31504 | 2.4 | 0.4 | Too many rows would still need their own entries. |  |
| 17:32.97 | 31589 | 7.6 | 0.6 | In that case, mibz2 can visit every row and overlap the waits by following several paths at once. |  |
| 17:41.13 | 31834 | 2.9 | 3.8 | It chooses how to handle each block for you. |  |

## 15. Three ways to call it (17:45.47 to 19:26.53)

### Calls: 17:45.47 to 19:26.53, frames 31964 to 34995

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 17:47.77 | 32033 | 2.6 | 0.7 | What you do choose is how to hand over the file. |  |
| 17:51.03 | 32131 | 6.4 | 0.6 | A large file has many blocks, and several threads can share them, once they know where each block starts. |  |
| 17:58.07 | 32342 | 6.2 | 0.5 | We'll compare three of mibz2's calls, which are the parallel reader, the in-memory reader, and decode parallel. |  |
| 18:04.80 | 32544 | 4.7 | 0.7 | The parallel reader is made for a stream, where the file arrives piece by piece. |  |
| 18:10.17 | 32705 | 5.8 | 0.5 | The letters in a block are stored as codes of different lengths, and nothing marks where one ends. |  |
| 18:16.47 | 32894 | 3.0 | 0.5 | You have to read one code to find the next. |  |
| 18:20.03 | 33001 | 5.7 | 0.5 | In this call, a single thread reads through the codes of every block, one after another. |  |
| 18:26.23 | 33187 | 5.1 | 0.8 | That way it knows exactly where each block ends, and it hands the blocks to the other threads. |  |
| 18:32.13 | 33364 | 4.3 | 0.8 | More threads help until all of them are waiting for that one. |  |
| 18:37.23 | 33517 | 6.6 | 2.4 | On our ten-core computer, that happened at about eight threads, with a little under six gigabytes of text a second. |  |
| 18:46.27 | 33788 | 5.1 | 0.8 | The in-memory reader is made for a compressed file that is already in memory as a whole. |  |
| 18:52.20 | 33966 | 9.8 | 0.7 | Every block begins with the same mark, so all the threads can search for those marks at the same time, and then each one reads its own blocks. |  |
| 19:02.73 | 34282 | 1.8 | 1.5 | Nobody has to wait for a single reader. |  |
| 19:06.03 | 34381 | 6.4 | 0.7 | mibz2 does this on Linux, with an Intel or AMD processor that has, as a rule, at least eight cores. | On Linux, with an Intel or AMD processor and, as a rule, at least eight cores. |
| 19:13.17 | 34595 | 2.4 | 0.8 | Elsewhere, this call works like the first one. |  |
| 19:16.37 | 34691 | 6.7 | 5.8 | On our computer, with ten threads, it reached nearly eight gigabytes a second, and then all ten cores were busy. |  |

## 16. Choosing a call (19:26.53 to 20:18.47)

### Choose: 19:26.53 to 20:18.47, frames 34996 to 36553

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 19:28.83 | 35065 | 6.6 | 0.9 | Both of these readers give you the text piece by piece, and they use the same few pieces of memory again and again. |  |
| 19:36.30 | 35289 | 4.5 | 0.6 | The third call, decode parallel, gives you the whole text in one piece. |  |
| 19:41.43 | 35443 | 5.8 | 0.7 | For that it needs new memory for the whole text, and preparing new memory takes time. |  |
| 19:47.90 | 35637 | 5.3 | 0.5 | It ran at about six gigabytes a second, and nothing comes back until everything is done. | About 6 GB/s, and nothing until the end. |
| 19:53.70 | 35811 | 3.7 | 0.4 | So if your file arrives as a stream, use the parallel reader. |  |
| 19:57.80 | 35934 | 3.7 | 0.7 | If the whole file is already in memory, use the in-memory reader. |  |
| 20:02.23 | 36067 | 4.5 | 0.9 | And if it is in memory and you need the whole text at once, use decode parallel. |  |
| 20:07.60 | 36228 | 1.0 | 1.4 | These speeds are for Wikidata. |  |
| 20:10.03 | 36301 | 5.0 | 5.8 | Ordinary written text is several times slower, so do measure with your own files. |  |

## 17. Fewer steps (20:18.47 to 20:46.97)

### Less: 20:18.47 to 20:46.97, frames 36554 to 37408

| starts | frame | spoken | then silent | narrator | on screen |
|---|---|---|---|---|---|
| 20:20.77 | 36623 | 2.8 | 0.8 | Remember the first nine characters of our little text? |  |
| 20:24.37 | 36731 | 2.7 | 0.8 | The ordinary walk needed nine steps to write them. |  |
| 20:27.83 | 36835 | 6.4 | 0.7 | With the shorter list, one hop wrote all nine and left us in exactly the same place, ready to write the space. |  |
| 20:34.97 | 37049 | 3.7 | 0.8 | That's what mibz2 gains when long runs let it join many paths at once. |  |
| 20:39.47 | 37184 | 4.6 | 2.9 | We get every character back, with fewer trips to memory to find out what comes next. |  |
