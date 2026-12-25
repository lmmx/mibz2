# Third cut: the narration

The first 15 chapters below are the film as it is now. The next cut follows them, with 17 chapters. The words are timed first and the picture is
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

# The next cut, 17 chapters

This takes the place of everything above once it is recorded. The small text is finished before the real block appears,
and "kept" is explained through the list in memory: a kept row still has its own entry. Chapters 1, 2, 4, 5, 6, 15 and 16
keep their recordings (the last two are 13 and 14 above). Chapters 3, 7 to 14 and 17 are to be recorded.

### 1. The promise

When bzip2 compresses a file, it puts the letters in a different order, so that equal letters end up side by side, where they pack into very little space. To get the file back, a decoder has to undo that shuffle.

The ordinary way is to follow a trail from one letter to the next, and only when you have found one letter do you learn where the next one is. For this little text, that takes thirty-three steps, each waiting for the one before.

[LOOK 2 | follow the dot through the 33 short steps]

mibz2 is a faster decoder. It finds steps that always go the same way, and joins them together before it sets off. Then six hops are enough for the same text.

[LOOK 2 | compare the six long arcs with the short steps above them]

We'll see how that is possible, which files it helps with, and which of mibz2's calls suits your own program.

### 2. Sorting the rotations

bzip2 cuts a large file into blocks, and packs each block separately. This little text is a block of its own, and we'll use it all the way through.

bzip2 begins by shortening long repeats. It keeps four of these six exclamation marks, and then writes a count to say that there are two more. We'll meet that count again at the very end.

Next, picture a square table. The first row is the text itself. For the second row, take the first letter off the front and put it at the back. Go on like this until every letter has had its turn at the front. These rows are called rotations.

[LOOK 2 | see one letter leave the front and arrive at the back]

Then bzip2 sorts the rows, like words in a dictionary. The rows are numbered from zero, and our original text has ended up as row number fourteen.

Now look at the six rows that start with N. In a rotation, the letter at the back is the one that came just before the front, and in the word banana, there is an A before every N. So all six rows end in A, and in the last column, those six A's stand side by side.

[LOOK 2 | find the N at the front of each row and the A at its end]

That is why bzip2 sorts the rows. It collects equal letters in the last column, and this is called the Burrows-Wheeler transform. bzip2 needs only the last column and the row number fourteen, so it never writes out the whole table.

### 3. Packing the last column

The last column is easy to pack, because the same few letters keep coming back. bzip2 keeps a list of the letters in use, and it stores each letter's place in that list. Whenever a letter is used, it moves to the front, so a letter that was used a moment ago has a small number.

The decoder keeps the same list, so it can turn the numbers back into letters. Counting from zero, the first number is two, and in place two there is an exclamation mark. So the decoder writes an exclamation mark at the start of the last column, and moves it to the front of the list.

The next number is three. Look at the punctuation mark in place three. Where will it go once we've written it?

[LOOK 2 | Outline the comma in slot 3. Write it into the last column, then show it moving to the head of the list.]

Straight to the front. So if we need the same mark again, we already know where to find it.

When a letter repeats, bzip2 only stores how many more of it there are. So a run of six N's takes up hardly any space.

At the end, the decoder has the whole last column again. All the right letters are there, but not in the order of the text.

### 4. What comes next?

How can the decoder get the text back? It knows that the text is row fourteen. Let's cheat for a moment, and look at the whole table. Row fourteen starts with an A, so the first letter of the text is an A. What comes next?

Take that first letter, and put it at the back, as we did before. Now the second letter of the text is at the front. We have seen this rotation already, because every rotation is somewhere in the table. This one is row five. It ends in the A that we have just read, and it starts with a space. So the second letter of the text is a space.

[LOOK 2 | the A is at the front of row fourteen and at the back of row five]

That is the whole trick. Find the row where our letter is at the back, and the next letter of the text is at the front of that same row.

But the decoder doesn't have the whole table. It has only the last column. It can work out the first column, because the first column has the same letters in sorted order. Everything in between is gone. And in the last column, there are twelve A's. Which of them is ours?

[LOOK 3 | look for the right A among the twelve before the answer comes]

### 5. Finding the right letter

Look at the twelve rows that start with A. They all have the same first letter, so it is the rest of the row that decides their order. Now move the A of each row to the back. The rest of the row comes to the front, and it still decides the order. So these twelve A's stand in the same order in both columns.

Row fourteen is the third row that starts with A. So our A is the third A in the last column, and that one is at the end of row five. We have found the right row without seeing the middle of the table.

[LOOK 2 | count one, two, three in the first column, and one, two, three in the last]

Now try the next one yourself. Row five starts with a space, and it is the fifth row that does. So which space in the last column is ours?

[LOOK 3 | count to the fifth space in the last column]

It is the fifth one, at the end of row twenty-six. And row twenty-six starts with a B, so our text goes on with a B.

Let's turn the table on its side, so that the first column runs along the top and the last column along the bottom, with every row standing upright. Now we can draw a line from each letter at the top to that very same letter at the bottom. To read the text, follow a line down, write the letter, and go straight up to the next one. After thirty-three steps, every letter is back in its place.

[LOOK 5 | follow the walk as it speeds up, and watch the text fill in]

### 6. Why it's slow

In memory, all these lines are kept in one long list, with an entry for every row. The entry for row five holds the letter at its end, which is our A, and the number twenty-six, because that is the row to visit next.

In a large file, one block can have nine hundred thousand rows. A list of that size doesn't fit into the fastest memory of a processor, and the trail jumps all over it. On our desktop computer, one jump took about sixty clock cycles.

A processor can often hide a delay like that by starting the next piece of work early. But here, the number of the next row is inside the entry that the processor is still waiting for. So a single walk can't start its next step early. What we can do is give it fewer steps.

[LOOK 2 | see that each wait starts only when the one before it ends]

### 7. Rows that travel together

Look along the bottom of the diagram. This is the last column of our sorted table. Can you find six N's standing side by side?

[LOOK 2 | Leave the full diagram still. Then underline the six adjacent Ns along the bottom.]

Follow their lines back up to the top. The six N's are neighbours there too, and they're in the same order. We can draw all six lines together as one ribbon.

[LOOK 2 | Trace one line up, then let the other five join it. Hold the finished ribbon.]

Now try the letter A. All twelve A's sit together at the top. Where do their lines land?

[LOOK 2.5 | Keep the twelve starting points lit. Give the viewer time to find the three groups below.]

At the bottom, we have three A's together, then another three, and finally six. So we'll need three ribbons.

[LOOK 2 | Bracket the three groups below and show the matching divisions above.]

It takes work to make a ribbon. We want enough lines in each one to make that work worthwhile. For our little example, we'll make a ribbon whenever we find three or more matching characters together along the bottom.

[LOOK 2 | Form the remaining ribbons. Keep the six single lines visible and leave all row numbers in place.]

Six lines are still on their own. What happens to the rows where those lines land?

### 8. Which rows do we keep?

Remember the list in memory? At the moment, there's an entry for every row. Each entry holds one letter, and the number of the row to visit next.

What would a shorter list look like? Let's try a shortcut, starting at row fourteen.

[LOOK 2 | Bring back the ordinary list from chapter 6. Mark 14 as the start. Keep the row numbers attached to the diagram.]

Suppose we put the first nine characters together in one entry. That takes us all the way to row two.

[LOOK 3 | Show the nine ordinary steps from 14 to 2 as a still. Leave the nine written cells visible. Draw one arc over those same steps.]

We'd still look up row fourteen to begin the hop. Then we'd look up row two to start the next one. We could skip the eight lookups in between, because we've already got all their characters.

[LOOK 2.5 | Fade just the eight interior row markers on the preview. Hold the nine output cells and the two endpoints still.]

A row that still has its own entry in the shorter list is called a kept row. We'll mark those rows in gold.

[LOOK 2 | Mark 14 and 2 with gold outlines and a stop marker. Label "Kept row" and "Has its own entry". Restore the full diagram.]

So why keep row two and skip row five? They both start with a space.

[LOOK 2 | Frame rows 2 and 5 from top to bottom. Use a visible space symbol at the top of both.]

Look at the bottom of row five. The letter A belongs to a group of three. That gives us a ribbon coming into row five. We can join it to the path out, and go straight through.

[LOOK 2 | Bracket the As at rows 3 to 5. Follow the incoming line to 5, then the outgoing line. Keep the A visible.]

Now look at the punctuation mark at the bottom of row two. There are only two of those marks together. A join costs about the same however many lines are in the ribbon, and for two lines it isn't worth it. So row two keeps its own entry.

[LOOK 2.5 | Bracket the two comma glyphs at rows 1 and 2. Mark both rows in gold. Keep row 5 alongside for comparison.]

In our example, we keep every row where the bottom character stands alone or comes in a pair. The starting row always gets an entry of its own, whatever is at the bottom.

[LOOK 3 | Mark rows 0, 1, 2, 12, 13 and 14. Add a start marker at 14, and label the +2 at its bottom "the count". Hold all six stops together.]

That leaves six stops. Now let's see exactly what goes into the first entry.

### 9. The first return

Let's check that shortcut. Starting at row fourteen, follow the ordinary walk, one step at a time. Watch for the first gold row we reach after we leave.

[LOOK 4 | Trace 14 → 5 → 26 → 23 → 32 → 20 → 29 → 17 → 11 → 2. Write one character per step. Stop with row 2 framed and the following space unwritten.]

We've reached row two. Look at what we've written. It's the phrase "a banana", including the punctuation mark immediately after it. That's nine characters in all.

[LOOK 2 | Bracket the exact nine cells "a banana,". Let the viewer count them. Leave the space after the punctuation empty.]

This is our first return to a gold row. We started at fourteen and arrived at two. Returning just means we've reached one of the gold rows again.

We call the piece of text we wrote on the way a first-return word.

[LOOK 2 | Label the nine cells "First-return word". Keep "From row 14" and "To row 2" at the ends.]

So the entry for row fourteen gives us two things. It holds the nine characters to write, and the number of the next row to visit, which is row two.

[LOOK 2.5 | Reveal one entry with the text and destination in separate fields. Replace the nine steps with one hop and hold the matching endpoints.]

What about the space that comes next? Which hop writes it?

[LOOK 2 | Point to the empty cell immediately after the punctuation. Keep the current row marker on 2.]

The hop from row two writes that space and takes us to row thirteen. A single space can be a whole first-return word.

[LOOK 2 | Fill that cell alone. Compare the nine-character hop with the one-character hop.]

We found that first word by taking all nine steps. If the decoder has to do that anyway, where's the saving?

### 10. Joining two ribbons

The decoder can build several pieces of text at once. Let's see how it does that using just the two outside columns.

[LOOK 1.5 | Hide the answer text. Show the same numbered diagram with the six stops still marked.]

Look at the six rows on the far right. Each ends with the letter A. If we follow a line down to one of those A's, what will we write next?

[LOOK 2.5 | Follow a single line down to an A. Hold before tracing straight up the same row.]

At the top of that row is the letter N. So we'll write the A and then the N. Now look at the other five rows. Every one of them gives us the same pair.

[LOOK 2 | Light the six A and N pairs. Keep the path through the first pair distinct.]

We can pass straight through all six rows because none of them is a gold stop. One ribbon brings us in, and another takes us out. We can join the two ribbons.

[LOOK 2.5 | Join the ribbons. Show six separate paths, each carrying "an".]

One join has given us six shortcuts. Each shortcut writes two letters.

Now look at the three rows just to the left. They end in a space and start with the letter B. What will the next join write?

[LOOK 2 | Trace one path and hold the answer back.]

A space followed by the letter B.

[LOOK 2 | Join the three paths. Keep both finished ribbons visible.]

Follow those three paths down to the B's, and straight up. They lead into the ribbon that writes the A and the N. That ribbon has six paths. How many of the six do we need?

[LOOK 2.5 | Align the three incoming paths with the three matching paths of the wider ribbon. Bracket the overlap.]

Only three. We split the wide ribbon down the middle. We join the three paths that line up, and leave the other three for later.

[LOOK 3 | Split the width, keeping each "an" intact. Highlight one joined path carrying "␠ban".]

Each of the three new paths now writes a space followed by the first three letters of banana.

### 11. What goes in each entry?

Every time we join two paths, we keep the characters from both, in the order the ordinary walk would have written them. The three paths that we left for later are joined in the same way.

[LOOK 3 | The other three paths of the split ribbon are joined as well. Follow one piece as "␠ban" grows to "␠banan" and then "␠banana".]

Watch what happens when a path reaches a gold row. That's where one hop ends and the next begins.

[LOOK 4 | Complete the remaining joins, then hold the six entries. Keep the original row numbers on screen even if their positions change.]

Now all six entries are ready. It took fourteen joins, and we never had to follow the walk to make them. Let's check the entry for our starting row.

[LOOK 2 | Enlarge the entry for 14. Reveal "a banana," and "Next row 2".]

It gives us the nine characters we found earlier, and it sends us to row two. Both answers agree with the ordinary walk.

This way of building a shorter walk is called first-return induction. There is a mathematical proof that a join never changes what the walk writes, or where it goes next. A program called Lean has checked that proof. It is about the method, and not about every line of the decoder.

[LOOK 2 | Leave the matching text and destination side by side. Keep the proof reference secondary.]

### 12. Six hops

Let's read our text using just the six gold rows. The first hop starts at row fourteen and takes us to row two. The second writes a single space.

[LOOK 3 | Play those two hops, then hold the space separately from the first nine characters.]

Now follow the remaining four hops. Watch for the count that bzip2 wrote when it shortened the exclamation marks.

[LOOK 4 | Play the four hops. Stop on the count byte after the four exclamation marks.]

There's the count. It tells us to write two more exclamation marks. That gives us all six, and our original text is back.

[LOOK 2.5 | Expand the count, then align the recovered text with the original. Hold both still.]

The ordinary walk took thirty-three steps. We did some work in advance, making fourteen joins. Then the walk itself took just six hops.

[LOOK 3 | Hold the completed example. Label preparation and walk separately. End this chapter here, with no Wikidata figures visible.]

### 13. A block from Wikidata

How much of the walk can we save on a much larger block?

[LOOK 2 | Open on a fresh chapter title. Replace the small example with the Wikidata block. Keep the gold stop symbol in the same position in the key.]

This is one block from a Wikidata file. It has nearly nine hundred thousand rows. As before, gold marks the rows that keep their own entries.

[LOOK 3 | Show the block and key at full size. Let the viewer find the gold portion before adding percentages.]

For the banana example, we made ribbons as soon as we found three matching characters together. We chose three so we could see the method at work.

For real files, mibz2 asks for more. It only makes a ribbon where at least seventeen matching characters stand together. With that rule, our little example wouldn't have had any ribbons at all.

[LOOK 2 | Compare the two thresholds, then leave only "Wikidata · 17 or more" visible.]

But in this block, about nine out of every ten rows belong to ribbons. That leaves just one in ten as a separate stop.

[LOOK 3 | Divide the same bar into tenths. Mark the retained tenth with the same stop symbol and gold colour.]

So the walk goes from nearly nine hundred thousand steps to about ninety thousand hops.

[LOOK 3 | Hold 899,931 steps and 89,874 hops side by side. Keep the scales comparable. Leave the construction count for the next beat.]

It took about eleven thousand joins to prepare those hops. A single join can help thousands of paths at once when the ribbons are wide enough.

[LOOK 2 | Put 11,215 joins under "Preparation". Keep 89,874 hops under "Walk".]

Each hop can still leave the processor waiting for the next row. But a walk doesn't have to begin at the start of the text. It can set off from any gold row, and write a different piece of the text from there.

So on this block, one thread takes turns with twelve walks. While one of them waits for a reply from memory, the others can move ahead. At the end, their pieces are put in the right order.

[LOOK 3 | Show one thread with twelve walks. Follow one stalled walk and one advancing walk, then hold.]

### 14. Where does the time go?

On the Wikidata block, the shorter walk needs about a tenth as many steps. Does that make the whole decoder ten times faster?

[LOOK 2 | Hold the comparison before replacing it with the time breakdown.]

No. The decoder still has to unpack the data and check the result. And there's a cost to building the shorter walk in the first place.

This bar shows where one thread spent its time decoding the Wikidata file. Find the part where it prepares the shortcuts. Now compare it with the time spent following the hops and writing the text.

[LOOK 3 | Highlight preparation, then walking and writing. Hold both together. Keep the measurement version, 0.5.33, visible.]

On this test, preparing the shortcuts actually took a little longer than using them. Even so, it was worth it. When mibz2 first began to use this method, it decoded the Wikidata file seven to eleven percent faster, on eight threads or more.

[LOOK 2 | Hold those two sections. Then show "0.5.7 against 0.5.6, Wikidata, 8 to 20 threads, 7–11% faster".]

So when is it worth doing? On Wikidata, long runs let each join help many paths. In ordinary prose, the runs are often much shorter. Too many rows would still need their own entries.

In that case, mibz2 can visit every row and overlap the waits by following several paths at once. It chooses how to handle each block for you.

[LOOK 2.5 | Close on the two choices, with the decision assigned to the decoder. Introduce the caller's choice in the next chapter.]

### 15. Three ways to call it

What you do choose is how to hand over the file. A large file has many blocks, and several threads can share them, once they know where each block starts. We'll compare three of mibz2's calls, which are the parallel reader, the in-memory reader, and decode parallel.

The parallel reader is made for a stream, where the file arrives piece by piece. The letters in a block are stored as codes of different lengths, and nothing marks where one ends. You have to read one code to find the next. In this call, a single thread reads through the codes of every block, one after another. That way it knows exactly where each block ends, and it hands the blocks to the other threads. More threads help until all of them are waiting for that one. On our ten-core computer, that happened at about eight threads, with a little under six gigabytes of text a second.

[LOOK 2 | see where the first curve becomes flat]

The in-memory reader is made for a compressed file that is already in memory as a whole. Every block begins with the same mark, so all the threads can search for those marks at the same time, and then each one reads its own blocks. Nobody has to wait for a single reader. mibz2 does this on Linux, with an Intel or AMD processor that has, as a rule, at least eight cores. Elsewhere, this call works like the first one. On our computer, with ten threads, it reached nearly eight gigabytes a second, and then all ten cores were busy.

[LOOK 2 | compare the two curves after eight threads]

### 16. Choosing a call

Both of these readers give you the text piece by piece, and they use the same few pieces of memory again and again. The third call, decode parallel, gives you the whole text in one piece. For that it needs new memory for the whole text, and preparing new memory takes time. It ran at about six gigabytes a second, and nothing comes back until everything is done.

So if your file arrives as a stream, use the parallel reader. If the whole file is already in memory, use the in-memory reader. And if it is in memory and you need the whole text at once, use decode parallel. These speeds are for Wikidata. Ordinary written text is several times slower, so do measure with your own files.

[LOOK 4 | read the table of the three calls]

### 17. Fewer steps

Remember the first nine characters of our little text? The ordinary walk needed nine steps to write them. With the shorter list, one hop wrote all nine and left us in exactly the same place, ready to write the space.

[LOOK 2 | Compare the two routes from 14 to 2 and highlight the empty cell for the next space.]

That's what mibz2 gains when long runs let it join many paths at once. We get every character back, with fewer trips to memory to find out what comes next.

[LOOK 3 | Hold the two identical texts, with the counts of 33 steps and six hops. Keep the 14 preparation joins labelled separately.]
