# Third cut: the narration

Not recorded or drawn yet. The film on this branch is still the second cut. The words are timed first and the picture is
cut to the recording. `[LOOK 3 | ...]` is about three seconds of silence, with what the viewer should be looking for. It is
added in the edit and is not spoken. For the voice, "bzip2" is spelled "beezip two" and "mibz2" is spelled "mibbs two".

Every chapter is a video of its own, with a mark that shows the chapter and how far into it the viewer is. On screen in
chapter 13: the search for block marks runs on x86-64 Linux, as a rule with eight or more cores. In chapter 12: the bar
was measured on 0.5.33.

## 1. The promise

When bzip2 compresses a file, it puts the letters in a different order, so that equal letters end up side by side, where they pack into very little space. To get the file back, a decoder has to undo that shuffle.

The ordinary way is to follow a trail from one letter to the next, and only when you have found one letter do you learn where the next one is. For this little text, that takes thirty-three steps, each waiting for the one before.

[LOOK 2 | follow the dot through the 33 short steps]

mibz2 is a faster decoder. It finds steps that always go the same way, and joins them together before it sets off. Then six hops are enough for the same text.

[LOOK 2 | compare the six long arcs with the short steps above them]

We'll see how that is possible, which files it helps with, and which of mibz2's calls suits your own program.

## 2. Sorting the rotations

bzip2 cuts a large file into blocks, and packs each block separately. This little text is a block of its own, and we'll use it all the way through.

bzip2 begins by shortening long repeats. It keeps four of these six exclamation marks, and then writes a count to say that there are two more. We'll meet that count again at the very end.

Next, picture a square table. The first row is the text itself. For the second row, take the first letter off the front and put it at the back. Go on like this until every letter has had its turn at the front. These rows are called rotations.

[LOOK 2 | see one letter leave the front and arrive at the back]

Then bzip2 sorts the rows, like words in a dictionary. The rows are numbered from zero, and our original text has ended up as row number fourteen.

Now look at the six rows that start with N. In a rotation, the letter at the back is the one that came just before the front, and in the word banana, there is an A before every N. So all six rows end in A, and in the last column, those six A's stand side by side.

[LOOK 2 | find the N at the front of each row and the A at its end]

That is why bzip2 sorts the rows. It collects equal letters in the last column, and this is called the Burrows-Wheeler transform. bzip2 needs only the last column and the row number fourteen, so it never writes out the whole table.

## 3. Packing the last column

The last column is easy to pack, because the same few letters keep coming back. bzip2 keeps a list of the letters in use, and it stores each letter's place in that list. Whenever a letter is used, it moves to the front, so a letter that was used a moment ago has a small number.

The decoder keeps the same list, so it can turn the numbers back into letters. Counting from zero, the first number is two, and in place two there is an exclamation mark. So the decoder writes an exclamation mark at the start of the last column, and moves it to the front of the list. The next number is three, and now that means the comma.

[LOOK 2 | see the comma written into the column, and then moved to the front of the list]

When a letter repeats, bzip2 only stores how many more of it there are. So a run of six N's takes up hardly any space.

At the end, the decoder has the whole last column again. All the right letters are there, but not in the order of the text.

## 4. What comes next?

How can the decoder get the text back? It knows that the text is row fourteen. Let's cheat for a moment, and look at the whole table. Row fourteen starts with an A, so the first letter of the text is an A. What comes next?

Take that first letter, and put it at the back, as we did before. Now the second letter of the text is at the front. We have seen this rotation already, because every rotation is somewhere in the table. This one is row five. It ends in the A that we have just read, and it starts with a space. So the second letter of the text is a space.

[LOOK 2 | the A is at the front of row fourteen and at the back of row five]

That is the whole trick. Find the row where our letter is at the back, and the next letter of the text is at the front of that same row.

But the decoder doesn't have the whole table. It has only the last column. It can work out the first column, because the first column has the same letters in sorted order. Everything in between is gone. And in the last column, there are twelve A's. Which of them is ours?

[LOOK 3 | look for the right A among the twelve before the answer comes]

## 5. Finding the right letter

Look at the twelve rows that start with A. They all have the same first letter, so it is the rest of the row that decides their order. Now move the A of each row to the back. The rest of the row comes to the front, and it still decides the order. So these twelve A's stand in the same order in both columns.

Row fourteen is the third row that starts with A. So our A is the third A in the last column, and that one is at the end of row five. We have found the right row without seeing the middle of the table.

[LOOK 2 | count one, two, three in the first column, and one, two, three in the last]

Now try the next one yourself. Row five starts with a space, and it is the fifth row that does. So which space in the last column is ours?

[LOOK 3 | count to the fifth space in the last column]

It is the fifth one, at the end of row twenty-six. And row twenty-six starts with a B, so our text goes on with a B.

Let's turn the table on its side, so that the first column runs along the top and the last column along the bottom, with every row standing upright. Now we can draw a line from each letter at the top to that very same letter at the bottom. To read the text, follow a line down, write the letter, and go straight up to the next one. After thirty-three steps, every letter is back in its place.

[LOOK 5 | follow the walk as it speeds up, and watch the text fill in]

## 6. Why it's slow

In memory, all these lines are kept in one long list, with an entry for every row. The entry for row five holds the letter at its end, which is our A, and the number twenty-six, because that is the row to visit next.

In a large file, one block can have nine hundred thousand rows. A list of that size doesn't fit into the fastest memory of a processor, and the trail jumps all over it. On our desktop computer, one jump took about sixty clock cycles.

A processor can often hide a delay like that by starting the next piece of work early. But here, the number of the next row is inside the entry that the processor is still waiting for. So a single walk can't start its next step early. What we can do is give it fewer steps.

[LOOK 2 | see that each wait starts only when the one before it ends]

## 7. Rows that travel together

There is a run of six N's in the last column. Equal letters keep their order, so the same six N's also stand side by side in the first column. Their six lines all go the same way, and we can draw them as one ribbon.

Would that work for the A's too? In the first column, all twelve stand together. But in the last column, they are in three groups, of three, three and six. Each group stays together, but the groups come from different places. So the A's need three ribbons, one for each run in the last column.

[LOOK 3 | find the three groups of A's below, and the place where they meet above]

A ribbon helps most when the run is long, because one ribbon takes the place of many lines. So mibz2 makes ribbons only from long runs. In this small example, three letters are enough. In a real file, it takes seventeen.

The rows that end in a short run are kept as they are. We'll colour them gold, and call them the kept rows. Row fourteen would be kept in any case, because the text starts there. In our example, there are six gold rows.

This is a real block, from a large file of Wikidata. Nine out of ten of its rows are in long runs, so only one row in ten is gold. Could we walk through this block and stop only at the gold rows?

[LOOK 2 | see how little of the block is gold]

## 8. First return

Let's go back to our small text. Start at row fourteen, which is gold, and take ordinary steps. We write the letter A, a space, the word banana and a comma, and then we arrive at row two, which is gold again. That is the first time we have returned to a gold row, so these nine letters are called the first-return word of row fourteen.

[LOOK 2 | the nine letters lie between two gold rows]

If we knew this word in advance, and we knew that it leads to row two, we could write all nine letters at once and go straight there. The text would be the same, and we would be standing in the same row, but we would have made one hop in place of nine steps.

Row two has a first-return word as well. What it writes is a single space, and then we are at row thirteen, which is gold too. So a first-return word doesn't have to be a word in the usual sense. It is whatever the walk writes between one gold row and the next.

Each of the six gold rows has its own first-return word, and one after another, they make up the whole text.

[LOOK 3 | read the six words in the order of the text]

But we found these words by walking, and walking is what we want to avoid. mibz2 has to find them in another way, before it has read any of the text.

## 9. The joins

It can do that with the ribbons. Look at the last six rows, which end in A and start with N. When a walk comes down to one of these A's, it writes the A, goes straight up, and finds an N. None of these rows is gold, so it never has to stop here. Every walk that comes this way writes an A and then an N.

So we don't need to visit these rows one by one. mibz2 takes the ribbon that comes in with the A's and the ribbon that goes out with the N's, and joins them into one ribbon that writes both letters. Six rows are gone, and in six places in the text, two steps have become one.

[LOOK 4 | the six A's settle on the six N's, and six gaps close in the text]

Now look at the next three rows. They end in a space and start with B. What will this join write?

[LOOK 2 | work out the two letters before the ribbon shows them]

It writes a space and then a B, and three more rows are gone.

At the next three rows, something is different. The ribbon that comes in is three rows wide, and it writes a space and a B. But the ribbon that goes out is six rows wide. It writes an A and an N, and that pair appears six times in our text, three times after a B and three times after an N. Only the three after a B belong here. So mibz2 cuts the wide ribbon, joins the half that belongs here, and leaves the other half for later.

[LOOK 3 | three rows meet six, the ribbon is cut, and one half is joined]

## 10. The words are ready

From here on, mibz2 repeats these moves, and you can watch the words grow.

[LOOK 8 | the pieces of text on the ribbons grow longer, until each one reaches a gold row]

After fourteen joins, only the six gold rows are left. Each one has its first-return word, and the number of the gold row that comes next.

A ribbon is a single entry in memory, however wide it is, so a join costs about the same for six rows as for six thousand. In the Wikidata block, one join removes about seventy rows on average, and so it takes the place of about seventy steps.

[LOOK 2 | compare the number of joins with the number of rows they removed]

This method is called first-return induction. A mathematical model of it has been proved correct with Lean, which is a program that checks proofs.

## 11. Six hops

Now we can read the text. The rule is the same as before. Start at row fourteen, follow the line down, and write what you find there. This time it is a whole first-return word, and it brings us to row two. That was one hop.

[LOOK 5 | follow the other hops, and see each word join the end of the text]

The sixth word is the count that bzip2 wrote at the beginning. It says that two more exclamation marks belong here, so we put them back, and the text is complete.

We needed thirty-three steps before, and now it was fourteen joins and six hops. In the Wikidata block, eleven thousand joins turn almost nine hundred thousand steps into ninety thousand hops.

Each of those hops can still mean a wait. So mibz2 sets off from twelve gold rows at once, and while one walk is waiting, the others move on. When all of them are done, it puts their pieces in the right order.

## 12. Why not ten times faster?

With ten times fewer steps, is mibz2 ten times faster? No, because the walk is only one part of the work. This bar shows how one thread spends its time on the Wikidata file. The codes have to be unpacked first, and at the end, the result has to be checked. The joins don't make any of that shorter. And preparing and making the joins takes time as well, even a little more than following the hops and writing out the words.

[LOOK 3 | find preparing and making the joins in the bar, and compare them with the walk beside them]

So it depends on the file. Wikidata has many long runs, so the joins are worth their time. In ordinary written text, far more of the rows are in short runs, and there the joins would cost more than they save. In that case mibz2 visits every row after all, but it walks from thirty-two rows at once, so that the waits overlap. It makes this choice for you, block by block.

## 13. Three ways to call it

What you do choose is how to hand over the file. A large file has many blocks, and several threads can share them, once they know where each block starts. We'll compare three of mibz2's calls, which are the parallel reader, the in-memory reader, and decode parallel.

The parallel reader is made for a stream, where the file arrives piece by piece. The letters in a block are stored as codes of different lengths, and nothing marks where one ends. You have to read one code to find the next. In this call, a single thread reads through the codes of every block, one after another. That way it knows exactly where each block ends, and it hands the blocks to the other threads. More threads help until all of them are waiting for that one. On our ten-core computer, that happened at about eight threads, with a little under six gigabytes of text a second.

[LOOK 2 | see where the first curve becomes flat]

The in-memory reader is made for a compressed file that is already in memory as a whole. Every block begins with the same mark, so all the threads can search for those marks at the same time, and then each one reads its own blocks. Nobody has to wait for a single reader. mibz2 does this on Linux, with an Intel or AMD processor that has, as a rule, at least eight cores. Elsewhere, this call works like the first one. On our computer, with ten threads, it reached nearly eight gigabytes a second, and then all ten cores were busy.

[LOOK 2 | compare the two curves after eight threads]

## 14. Choosing a call

Both of these readers give you the text piece by piece, and they use the same few pieces of memory again and again. The third call, decode parallel, gives you the whole text in one piece. For that it needs new memory for the whole text, and preparing new memory takes time. It ran at about six gigabytes a second, and nothing comes back until everything is done.

So if your file arrives as a stream, use the parallel reader. If the whole file is already in memory, use the in-memory reader. And if it is in memory and you need the whole text at once, use decode parallel. These speeds are for Wikidata. Ordinary written text is several times slower, so do measure with your own files.

[LOOK 4 | read the table of the three calls]

## 15. Fewer steps

So bzip2 sorts the rotations of a text to bring equal letters together, and an ordinary decoder has to find its way back one letter at a time. mibz2 looks for the rows that travel together, and joins their ribbons until it knows everything that is written between one gold row and the next. Where runs are long, that leaves far fewer steps to wait for.

[LOOK 3 | the thirty-three steps and the six hops, both ending in the same text]

# New chapters 7 to 11, to be recorded

These take the place of chapters 7, 8 and 9 above, once they are recorded. The old 7 said too much at once: "kept" came
before any reason to keep a row, and the real block followed within a second. It is now three chapters, one for the
ribbons, one for the kept rows and one for the real block. The third join is explained from the rows themselves, not from
the text, which the decoder has not read yet. The film then has 17 chapters.

### 7. Rows that travel together

Along the bottom, in the last column, there is a run of six N's. Equal letters keep their order, so the same six N's also stand side by side in the first column, along the top. Their six lines all go the same way, and we can draw them as one ribbon.

[LOOK 1.5 | the six lines become one ribbon]

Would that work for the A's too? Along the top, all twelve stand together. But along the bottom, they are in three groups, of three, three and six. Each group stays together on the way down, but the three groups go to different places. So the A's need three ribbons, one for each run in the last column.

[LOOK 2.5 | the three groups of A's below, and the place where they meet above]

With a ribbon, mibz2 can deal with all of its lines at once, and that saves work. But making one takes a little work too, so we'll only do it where at least three equal letters stand side by side. Then most of the lines become ribbons, and six lines are left on their own.

[LOOK 2 | the six single lines]

### 8. Where to stop

An ordinary decoder stops at every row, because each row tells it where to go next.

But the rows in a ribbon all go the same way. So mibz2 can work out, just once, where the whole ribbon leads. And when one ribbon leads into another, it can join the two. If it does all of that before the decoder sets off, then the decoder can pass over those rows without stopping. We'll see how in a moment.

[LOOK 1.5 | the ribbons and their rows]

That leaves the six rows that have no ribbon. To find them, look at the letters along the bottom. Here is a single exclamation mark. Next to it is a run of only two. Over here are two spaces. And this is the count that bzip2 wrote after the exclamation marks. None of these runs has three letters, so none of these rows has a ribbon, and the decoder will still have to stop at each of them.

[LOOK 2 | the six rows, everything else dimmed]

We'll colour them gold, and call them the kept rows, because they are the only stops that we keep. The decoder won't stop at any of the other rows. We'll still need their letters, of course, and we'll come to that.

[LOOK 2.5 | six gold rows with their numbers]

One of the gold rows is row fourteen, where our text begins. It starts with an A, but the letter at its bottom end is the count, and that is why it has no ribbon. We would keep that one in any case, because the decoder has to start there.

So this is the plan. We stop at six rows, we pass over the other twenty-seven, and we still have to write exactly the same text.

[LOOK 2 | the gold rows among the ribbons]

### 9. A real block

Our text is very short. Would the same plan help with a real file?

[LOOK 1.5 | the small picture shrinks away and a wide one takes its place]

This is one block of a large file from Wikidata. It has about nine hundred thousand rows, and each of these bands is a ribbon.

[LOOK 2.5 | the ribbons of the real block]

For our small text, three rows were enough to make a ribbon. In a real file, a ribbon that thin isn't worth the work, so mibz2 only makes one where at least seventeen equal letters stand side by side.

[LOOK 1.5 | the thinnest ribbons]

Even so, nine out of ten rows are in a ribbon. Only one row in ten is gold.

[LOOK 2.5 | one bar, nine tenths dark and one tenth gold]

An ordinary decoder has to stop at all nine hundred thousand rows. With our plan, it would only stop at the gold ones, and that is about ninety thousand stops.

[LOOK 2 | the long bar and the short one]

But then, on the way from one gold row to the next, we would have to know what to write. That is what we need to find out.

### 10. First return

Here is our small text again, with its six gold rows. Start at row fourteen, which is gold, and take ordinary steps. We write the first nine letters of the text, and then we arrive at row two, which is gold again.

[LOOK 1 | row two]

This is the first time since we set out that we are back on a gold row. It isn't the same one, but it is one of the six that we kept. So these nine letters are called the first-return word of row fourteen.

[LOOK 2.5 | the nine letters lie between two gold rows]

If we knew this word in advance, and we knew that it leads to row two, we could write all nine letters at once and go straight there. The text would be the same, and we would be standing in the same row, but we would have made one hop in place of nine steps.

[LOOK 2 | nine short steps, and one long hop]

Row two has a first-return word as well. What it writes is a single space, and then we are at row thirteen, which is gold too. So a first-return word doesn't have to be a word in the usual sense. It is whatever the walk writes between one gold row and the next.

Each of the six gold rows has its own first-return word, and one after another, they make up the whole text.

[LOOK 3 | read the six words in the order of the text]

But we found these words by walking, and walking is what we want to avoid. mibz2 has to find them in another way, before it has read any of the text.

### 11. The joins

mibz2 can find the first-return words without walking, by joining ribbons. Look at the last six rows, which end in A and start with N. When a walk comes down to one of these A's, it writes the A, goes straight up, and finds an N. None of these rows is gold, so it never has to stop here. Every walk that comes this way writes an A and then an N.

[LOOK 2 | follow one path down to an A, straight up, and out along the N]

One ribbon comes down to the A's, and another ribbon sets out from the N's. mibz2 joins them into one ribbon that writes both letters.

[LOOK 2 | the two ribbons become one]

Six rows are gone, and in six places in the text, two steps have become one. mibz2 goes on like this until only the gold rows are left, and by then, each of them has its whole first-return word.

[LOOK 2.5 | the six places in the text]

Now look at the next three rows. They end in a space and start with B. What will this join write?

[LOOK 2 | try to answer]

It writes a space and then a B, and three more rows are gone.

[LOOK 1.5 | the three rows leave]

At the next three rows, something is different. They end in B and start with A. The ribbon that comes down here is three rows wide. But the ribbon that sets out from here is six rows wide, because it also sets out from the three rows next door. It is the first one that we made, so it already writes an A and an N.

[LOOK 2.5 | the narrow ribbon, the wide one, and the three rows next door]

The three rows next door end in N. A walk that comes through those rows has just written an N, and not a B, so they need a join of their own. That is why mibz2 cuts the wide ribbon in two. It joins the half that starts here, and leaves the other half for later.

[LOOK 3 | the ribbon is cut, and one half is joined]
