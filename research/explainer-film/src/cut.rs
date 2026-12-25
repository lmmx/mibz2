//! The cut: which picture is on screen at each moment, what the narrator says over it, and when nobody speaks.
//!
//! The scenes draw their own clocks. A [`Shot`] runs a stretch of one of them at a chosen pace, or holds a picture, so
//! the film can wait for the viewer without a scene being drawn again. The times are those of the recorded voice.

use crate::Film;
use crate::kit::act::{Entry, Picture};
use crate::kit::caption::{Cue, captions};
use crate::kit::frame::{card, progress};
use crate::kit::look::PAPER;
use crate::kit::time::ease;
use Which::*;
use fframes::{Duration, FFramesContext, Frame, Scene, Svgr, Video};
use std::sync::Arc;

/// The scenes, in the order of [`crate::acts`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    Pairs,
    Opening,
    Arrange,
    Unpack,
    Walk,
    Wait,
    Ribbons,
    Return,
    Joins,
    Expand,
    Tape,
    Tour,
    Settle,
    Work,
    Lanes,
    Guide,
    Close,
    Shuffle,
    Front,
    Square,
    Groups,
    Words,
    Blocks,
}

/// A stretch of a scene's own clock, and the seconds it is given. At 0 it takes what the beat has left: a movement is
/// slowed at most to [`SLOWEST`] and then holds its last picture.
#[derive(Debug, Clone, Copy)]
pub struct Shot {
    pub scene: Which,
    pub from: f32,
    pub to: f32,
    pub seconds: f32,
}

const fn shot(scene: Which, from: f32, to: f32, seconds: f32) -> Shot {
    Shot { scene, from, to, seconds }
}

const SLOWEST: f32 = 1.6;
const SMALLER: f32 = 0.95;
/// One picture gives way to another that does not continue it.
const DISSOLVE: f32 = 0.5;
/// When a chapter's number and name give way to its first picture. The first chapter has the film's own title.
const CARD: f32 = 1.8;
/// A chapter ends on plain paper, so that each one can be shown by itself.
const LEAVE: f32 = 0.5;

/// One line of the narrator, the silence after it, and what is seen meanwhile.
#[derive(Debug)]
pub struct Beat {
    pub spoken: f32,
    pub pause: f32,
    pub say: &'static str,
    /// The caption.
    pub text: &'static str,
    pub shots: &'static [Shot],
}

const fn beat(spoken: f32, pause: f32, say: &'static str, text: &'static str, shots: &'static [Shot]) -> Beat {
    Beat { spoken, pause, say, text, shots }
}

impl Beat {
    pub fn seconds(&self) -> f32 {
        self.spoken + self.pause
    }
}

#[derive(Debug)]
pub struct Part {
    /// How the command line addresses it: `film frame Joining@12s`.
    pub name: &'static str,
    pub chapter: &'static str,
    /// From the start of the chapter to its first word.
    pub lead: f32,
    pub beats: &'static [Beat],
}

pub const PARTS: &[Part] = &[
    Part {
        name: "Promise",
        chapter: "The promise",
        lead: 0.6,
        beats: &[
            beat(
                10.72,
                0.8,
                "When bzip2 compresses a file, it puts the letters in a different order, so that equal letters end up side by side, where they pack into very little space.",
                "",
                &[shot(Shuffle, 0.0, 4.6, 0.0)],
            ),
            beat(3.94, 0.6, "To get the file back, a decoder has to undo that shuffle.", "", &[shot(Shuffle, 6.6, 10.2, 0.0)]),
            beat(
                8.22,
                0.24,
                "The ordinary way is to follow a trail from one letter to the next, and only when you have found one letter do you learn where the next one is.",
                "",
                &[shot(Opening, 0.6, 1.7, 8.2)],
            ),
            beat(
                5.48,
                2.86,
                "For this little text, that takes thirty-three steps, each waiting for the one before.",
                "",
                &[shot(Opening, 1.7, 4.2, 0.0)],
            ),
            beat(1.38, 0.64, "mibz2 is a faster decoder.", "", &[shot(Opening, 4.2, 4.35, 1.0)]),
            beat(
                4.66,
                0.86,
                "It finds steps that always go the same way, and joins them together before it sets off.",
                "",
                &[shot(Opening, 4.35, 4.35, 0.0)],
            ),
            beat(2.38, 2.32, "Then six hops are enough for the same text.", "", &[shot(Opening, 4.35, 7.3, 0.0)]),
            beat(
                7.17,
                1.5,
                "We'll see how that is possible, which files it helps with, and which of mibz2's calls suits your own program.",
                "",
                &[shot(Opening, 7.3, 7.3, 0.0)],
            ),
        ],
    },
    Part {
        name: "Sort",
        chapter: "Sorting the rotations",
        lead: 3.24,
        beats: &[
            beat(3.96, 0.82, "bzip2 cuts a large file into blocks, and packs each block separately.", "", &[shot(Blocks, 0.0, 5.4, 0.0)]),
            beat(
                3.64,
                1.56,
                "This little text is a block of its own, and we'll use it all the way through.",
                "",
                &[shot(Blocks, 5.4, 9.0, 0.0)],
            ),
            beat(1.82, 0.82, "bzip2 begins by shortening long repeats.", "", &[shot(Arrange, 0.0, 1.6, 0.0)]),
            beat(
                5.88,
                0.7,
                "It keeps four of these six exclamation marks, and then writes a count to say that there are two more.",
                "",
                &[shot(Arrange, 1.6, 4.9, 0.0)],
            ),
            beat(2.4, 0.63, "We'll meet that count again at the very end.", "", &[shot(Arrange, 4.9, 4.9, 0.0)]),
            beat(1.54, 0.6, "Next, picture a square table.", "", &[shot(Arrange, 4.9, 5.35, 0.0)]),
            beat(1.88, 0.29, "The first row is the text itself.", "", &[shot(Arrange, 5.35, 5.45, 0.0)]),
            beat(
                4.74,
                0.68,
                "For the second row, take the first letter off the front and put it at the back.",
                "",
                &[shot(Arrange, 5.45, 7.0, 0.0)],
            ),
            beat(3.46, 0.86, "Go on like this until every letter has had its turn at the front.", "", &[shot(Arrange, 7.0, 8.85, 0.0)]),
            beat(1.78, 1.42, "These rows are called rotations.", "", &[shot(Arrange, 8.85, 8.85, 0.0)]),
            beat(4.04, 0.84, "Then bzip2 sorts the rows, like words in a dictionary.", "", &[shot(Arrange, 8.85, 12.0, 0.0)]),
            beat(
                5.06,
                0.74,
                "The rows are numbered from zero, and our original text has ended up as row number fourteen.",
                "",
                &[shot(Arrange, 12.0, 12.0, 0.0)],
            ),
            beat(2.2, 0.72, "Now look at the six rows that start with N.", "", &[shot(Arrange, 12.0, 13.2, 0.0)]),
            beat(
                9.68,
                0.6,
                "In a rotation, the letter at the back is the one that came just before the front, and in the word banana, there is an A before every N.",
                "",
                &[shot(Arrange, 13.2, 16.2, 0.0)],
            ),
            beat(
                7.14,
                1.78,
                "So all six rows end in A, and in the last column, those six A's stand side by side.",
                "",
                &[shot(Arrange, 16.2, 16.9, 0.0)],
            ),
            beat(2.64, 0.52, "That is why bzip2 sorts the rows.", "", &[shot(Arrange, 16.9, 16.9, 0.0)]),
            beat(
                5.4,
                1.72,
                "It collects equal letters in the last column, and this is called the Burrows-Wheeler transform.",
                "This is called the _Burrows-Wheeler transform_.",
                &[shot(Arrange, 16.9, 16.9, 0.0)],
            ),
            beat(
                5.744,
                1.7,
                "bzip2 needs only the last column and the row number fourteen, so it never writes out the whole table.",
                "",
                &[shot(Arrange, 16.9, 21.5, 0.0)],
            ),
        ],
    },
    Part {
        name: "Pack",
        chapter: "Packing the last column",
        lead: 2.3,
        beats: &[
            beat(
                5.24,
                0.88,
                "The last column is easy to pack, because the same few letters keep coming back.",
                "",
                &[shot(Arrange, 21.5, 21.5, 0.0)],
            ),
            beat(
                5.28,
                0.88,
                "bzip2 keeps a list of the letters in use, and it stores each letter's place in that list.",
                "",
                &[shot(Front, -4.0, -2.95, 0.0)],
            ),
            beat(
                6.52,
                0.56,
                "Whenever a letter is used, it moves to the front, so a letter that was used a moment ago has a small number.",
                "",
                &[shot(Front, -2.6, -1.0, 5.5)],
            ),
            beat(
                4.02,
                0.82,
                "The decoder keeps the same list, so it can turn the numbers back into letters.",
                "",
                &[shot(Front, -0.6, 0.6, 0.0)],
            ),
            beat(
                5.66,
                0.56,
                "Counting from zero, the first number is two, and in place two there is an exclamation mark.",
                "",
                &[shot(Front, 0.95, 2.1, 0.0)],
            ),
            beat(
                5.5,
                0.77,
                "So the decoder writes an exclamation mark at the start of the last column, and moves it to the front of the list.",
                "",
                &[shot(Front, 2.1, 5.6, 0.0)],
            ),
            beat(3.26, 1.6, "The next number is three, and now that means the comma.", "", &[shot(Front, 5.6, 10.7, 0.0)]),
            beat(4.6, 0.54, "When a letter repeats, bzip2 only stores how many more of it there are.", "", &[shot(Front, 10.7, 14.5, 0.0)]),
            beat(3.16, 1.38, "So a run of six N's takes up hardly any space.", "", &[shot(Front, 14.5, 18.6, 0.0)]),
            beat(3.92, 0.9, "At the end, the decoder has the whole last column again.", "", &[shot(Front, 18.6, 18.6, 0.0)]),
            beat(3.72, 1.7, "All the right letters are there, but not in the order of the text.", "", &[shot(Front, 18.6, 18.6, 0.0)]),
        ],
    },
    Part {
        name: "Next",
        chapter: "What comes next?",
        lead: 2.3,
        beats: &[
            beat(2.12, 0.82, "How can the decoder get the text back?", "", &[shot(Arrange, 21.5, 21.5, 0.0)]),
            beat(1.42, 1.38, "It knows that the text is row fourteen.", "", &[shot(Arrange, 21.5, 21.5, 0.0)]),
            beat(2.62, 0.96, "Let's cheat for a moment, and look at the whole table.", "", &[shot(Square, 0.0, 0.95, 0.0)]),
            beat(
                4.78,
                0.62,
                "Row fourteen starts with an A, so the first letter of the text is an A.",
                "",
                &[shot(Square, 0.95, 4.2, 0.0)],
            ),
            beat(0.92, 0.87, "What comes next?", "", &[shot(Square, 4.2, 4.2, 0.0)]),
            beat(3.76, 0.88, "Take that first letter, and put it at the back, as we did before.", "", &[shot(Square, 4.2, 6.35, 0.0)]),
            beat(2.58, 0.89, "Now the second letter of the text is at the front.", "", &[shot(Square, 6.35, 7.9, 0.0)]),
            beat(
                4.6,
                0.52,
                "We have seen this rotation already, because every rotation is somewhere in the table.",
                "",
                &[shot(Square, 7.9, 9.65, 0.0)],
            ),
            beat(1.4, 1.3, "This one is row five.", "", &[shot(Square, 9.65, 10.1, 0.0)]),
            beat(3.86, 0.62, "It ends in the A that we have just read, and it starts with a space.", "", &[shot(Square, 10.1, 12.0, 0.0)]),
            beat(3.44, 1.8, "So the second letter of the text is a space.", "", &[shot(Square, 12.0, 13.15, 0.0)]),
            beat(1.18, 0.82, "That is the whole trick.", "", &[shot(Square, 13.15, 13.15, 0.0)]),
            beat(
                6.32,
                0.6,
                "Find the row where our letter is at the back, and the next letter of the text is at the front of that same row.",
                "",
                &[shot(Square, 13.15, 16.3, 0.0)],
            ),
            beat(2.68, 0.71, "But the decoder doesn't have the whole table.", "", &[shot(Square, 16.8, 18.0, 0.0)]),
            beat(1.78, 0.78, "It has only the last column.", "", &[shot(Square, 18.0, 18.4, 0.0)]),
            beat(
                5.3,
                0.9,
                "It can work out the first column, because the first column has the same letters in sorted order.",
                "",
                &[shot(Square, 18.4, 20.35, 0.0)],
            ),
            beat(1.74, 0.74, "Everything in between is gone.", "", &[shot(Square, 20.35, 21.2, 0.0)]),
            beat(2.84, 0.84, "And in the last column, there are twelve A's.", "", &[shot(Square, 21.2, 22.6, 0.0)]),
            beat(1.78, 3.5, "Which of them is ours?", "", &[shot(Square, 22.6, 23.9, 0.0)]),
        ],
    },
    Part {
        name: "Which",
        chapter: "Finding the right letter",
        lead: 2.3,
        beats: &[
            beat(2.54, 0.58, "Look at the twelve rows that start with A.", "", &[shot(Square, 24.6, 25.8, 0.0)]),
            beat(
                4.64,
                0.78,
                "They all have the same first letter, so it is the rest of the row that decides their order.",
                "",
                &[shot(Square, 25.8, 27.2, 0.0)],
            ),
            beat(2.16, 0.88, "Now move the A of each row to the back.", "", &[shot(Square, 27.3, 29.4, 0.0)]),
            beat(
                3.44,
                0.7,
                "The rest of the row comes to the front, and it still decides the order.",
                "",
                &[shot(Square, 29.4, 32.0, 0.0)],
            ),
            beat(3.66, 1.15, "So these twelve A's stand in the same order in both columns.", "", &[shot(Square, 32.0, 33.8, 0.0)]),
            beat(3.04, 0.62, "Row fourteen is the third row that starts with A.", "", &[shot(Square, 33.8, 35.0, 0.0)]),
            beat(
                5.32,
                1.23,
                "So our A is the third A in the last column, and that one is at the end of row five.",
                "",
                &[shot(Square, 35.0, 36.2, 0.0)],
            ),
            beat(3.42, 2.14, "We have found the right row without seeing the middle of the table.", "", &[shot(Square, 36.2, 38.0, 0.0)]),
            beat(1.16, 1.04, "Now try the next one yourself.", "", &[shot(Square, 38.0, 39.0, 0.0)]),
            beat(3.98, 0.98, "Row five starts with a space, and it is the fifth row that does.", "", &[shot(Square, 39.0, 40.3, 0.0)]),
            beat(3.06, 3.68, "So which space in the last column is ours?", "", &[shot(Square, 40.3, 41.6, 0.0)]),
            beat(2.28, 1.09, "It is the fifth one, at the end of row twenty-six.", "", &[shot(Square, 42.8, 44.4, 0.0)]),
            beat(6.58, 0.55, "And row twenty-six starts with a B, so our text goes on with a B.", "", &[shot(Square, 44.4, 46.3, 0.0)]),
            beat(
                9.52,
                0.88,
                "Let's turn the table on its side, so that the first column runs along the top and the last column along the bottom, with every row standing upright.",
                "",
                &[shot(Square, 46.3, 50.6, 0.0)],
            ),
            beat(
                5.0,
                0.76,
                "Now we can draw a line from each letter at the top to that very same letter at the bottom.",
                "",
                &[shot(Square, 50.6, 53.0, 0.0)],
            ),
            beat(
                6.02,
                0.77,
                "To read the text, follow a line down, write the letter, and go straight up to the next one.",
                "",
                &[shot(Walk, 15.0, 22.4, 7.2)],
            ),
            beat(
                3.9,
                5.0,
                "After thirty-three steps, every letter is back in its place.",
                "",
                &[shot(Walk, 22.4, 31.1, 7.2), shot(Walk, 31.1, 32.5, 0.0)],
            ),
        ],
    },
    Part {
        name: "Slow",
        chapter: "Why it’s slow",
        lead: 2.3,
        beats: &[
            beat(
                5.44,
                0.64,
                "In memory, all these lines are kept in one long list, with an entry for every row.",
                "",
                &[shot(Wait, 0.0, 2.6, 0.0)],
            ),
            beat(
                9.08,
                0.64,
                "The entry for row five holds the letter at its end, which is our A, and the number twenty-six, because that is the row to visit next.",
                "",
                &[shot(Wait, 2.6, 4.58, 0.0)],
            ),
            beat(4.08, 0.87, "In a large file, one block can have nine hundred thousand rows.", "", &[shot(Wait, 4.58, 7.2, 0.0)]),
            beat(
                6.44,
                0.12,
                "A list of that size doesn't fit into the fastest memory of a processor, and the trail jumps all over it.",
                "",
                &[shot(Wait, 7.2, 9.2, 0.0)],
            ),
            beat(4.18, 0.72, "On our desktop computer, one jump took about sixty clock cycles.", "", &[shot(Wait, 9.2, 11.0, 0.0)]),
            beat(
                4.54,
                0.8,
                "A processor can often hide a delay like that by starting the next piece of work early.",
                "",
                &[shot(Wait, 11.0, 11.0, 0.0)],
            ),
            beat(
                5.58,
                0.64,
                "But here, the number of the next row is inside the entry that the processor is still waiting for.",
                "",
                &[shot(Wait, 4.3, 4.58, 0.0)],
            ),
            beat(2.86, 0.84, "So a single walk can't start its next step early.", "", &[shot(Wait, 9.2, 11.0, 0.0)]),
            beat(2.81, 2.1, "What we can do is give it fewer steps.", "", &[shot(Wait, 11.0, 11.0, 0.0)]),
        ],
    },
    Part {
        name: "Together",
        chapter: "Rows that travel together",
        lead: 2.3,
        beats: &[
            beat(2.88, 0.92, "There is a run of six N's in the last column.", "", &[shot(Ribbons, 0.0, 1.6, 0.0)]),
            beat(
                6.58,
                0.74,
                "Equal letters keep their order, so the same six N's also stand side by side in the first column.",
                "",
                &[shot(Ribbons, 1.6, 3.3, 0.0)],
            ),
            beat(
                4.14,
                0.74,
                "Their six lines all go the same way, and we can draw them as one ribbon.",
                "",
                &[shot(Ribbons, 3.3, 5.2, 0.0)],
            ),
            beat(1.38, 0.74, "Would that work for the A's too?", "", &[shot(Groups, 0.0, 1.0, 0.0)]),
            beat(2.54, 0.64, "In the first column, all twelve stand together.", "", &[shot(Groups, 1.0, 3.0, 0.0)]),
            beat(
                5.32,
                0.62,
                "But in the last column, they are in three groups, of three, three and six.",
                "",
                &[shot(Groups, 3.0, 5.6, 0.0)],
            ),
            beat(4.0, 0.24, "Each group stays together, but the groups come from different places.", "", &[shot(Groups, 5.6, 5.6, 0.0)]),
            beat(5.16, 2.4, "So the A's need three ribbons, one for each run in the last column.", "", &[shot(Groups, 6.0, 8.9, 0.0)]),
            beat(
                5.42,
                0.19,
                "A ribbon helps most when the run is long, because one ribbon takes the place of many lines.",
                "",
                &[shot(Ribbons, 9.6, 9.65, 0.0)],
            ),
            beat(3.7, 0.19, "So mibz2 makes ribbons only from long runs.", "", &[shot(Ribbons, 9.65, 11.1, 0.0)]),
            beat(3.56, 0.38, "In this small example, three letters are enough.", "", &[shot(Ribbons, 11.1, 11.1, 0.0)]),
            beat(2.18, 0.9, "In a real file, it takes seventeen.", "", &[shot(Ribbons, 11.1, 11.1, 0.0)]),
            beat(
                3.92,
                0.56,
                "The rows that end in a short run are kept as they are.",
                "Rows that end in a short run are [kept].",
                &[shot(Ribbons, 11.1, 11.78, 0.0)],
            ),
            beat(2.82, 1.16, "We'll colour them gold, and call them the kept rows.", "", &[shot(Ribbons, 11.78, 13.8, 0.0)]),
            beat(
                3.92,
                0.72,
                "Row fourteen would be kept in any case, because the text starts there.",
                "",
                &[shot(Ribbons, 13.8, 13.8, 0.0)],
            ),
            beat(2.68, 0.66, "In our example, there are six gold rows.", "", &[shot(Ribbons, 13.8, 13.8, 0.0)]),
            beat(2.96, 0.94, "This is a real block, from a large file of Wikidata.", "", &[shot(Ribbons, 14.0, 16.2, 0.0)]),
            beat(
                5.2,
                0.96,
                "Nine out of ten of its rows are in long runs, so only one row in ten is gold.",
                "",
                &[shot(Ribbons, 16.2, 20.4, 0.0)],
            ),
            beat(2.76, 2.1, "Could we walk through this block and stop only at the gold rows?", "", &[shot(Ribbons, 20.4, 20.4, 0.0)]),
        ],
    },
    Part {
        name: "FirstReturn",
        chapter: "First return",
        lead: 2.3,
        beats: &[
            beat(1.98, 0.96, "Let's go back to our small text.", "", &[shot(Return, 0.0, 0.35, 0.0)]),
            beat(3.82, 0.62, "Start at row fourteen, which is gold, and take ordinary steps.", "", &[shot(Return, 0.35, 0.8, 0.0)]),
            beat(
                8.34,
                0.88,
                "We write the letter A, a space, the word banana and a comma, and then we arrive at row two, which is gold again.",
                "",
                &[shot(Return, 0.8, 3.8, 8.0)],
            ),
            beat(
                7.36,
                2.24,
                "That is the first time we have returned to a gold row, so these nine letters are called the first-return word of row fourteen.",
                "A _first-return word_: from one gold row to the next.",
                &[shot(Return, 3.8, 5.0, 0.0)],
            ),
            beat(
                7.74,
                0.44,
                "If we knew this word in advance, and we knew that it leads to row two, we could write all nine letters at once and go straight there.",
                "",
                &[shot(Words, 0.0, 1.9, 0.0)],
            ),
            beat(
                7.54,
                0.62,
                "The text would be the same, and we would be standing in the same row, but we would have made one hop in place of nine steps.",
                "",
                &[shot(Words, 1.9, 3.0, 0.0)],
            ),
            beat(2.74, 0.62, "Row two has a first-return word as well.", "", &[shot(Words, 3.0, 4.3, 0.0)]),
            beat(
                5.86,
                1.06,
                "What it writes is a single space, and then we are at row thirteen, which is gold too.",
                "",
                &[shot(Words, 4.3, 5.6, 0.0)],
            ),
            beat(4.22, 0.82, "So a first-return word doesn't have to be a word in the usual sense.", "", &[shot(Words, 5.6, 5.6, 0.0)]),
            beat(4.2, 0.76, "It is whatever the walk writes between one gold row and the next.", "", &[shot(Words, 5.6, 5.6, 0.0)]),
            beat(
                7.62,
                2.98,
                "Each of the six gold rows has its own first-return word, and one after another, they make up the whole text.",
                "",
                &[shot(Words, 5.6, 11.0, 0.0)],
            ),
            beat(
                4.12,
                1.54,
                "But we found these words by walking, and walking is what we want to avoid.",
                "",
                &[shot(Return, 5.5, 8.0, 0.0)],
            ),
            beat(
                4.73,
                1.9,
                "mibz2 has to find them in another way, before it has read any of the text.",
                "",
                &[shot(Return, 13.0, 17.0, 0.0)],
            ),
        ],
    },
    Part {
        name: "Joining",
        chapter: "The joins",
        lead: 2.3,
        beats: &[
            beat(1.56, 0.9, "It can do that with the ribbons.", "", &[shot(Joins, 0.0, 0.3, 0.0)]),
            beat(4.32, 0.82, "Look at the last six rows, which end in A and start with N.", "", &[shot(Joins, 0.3, 2.8, 0.0)]),
            beat(
                6.96,
                0.9,
                "When a walk comes down to one of these A's, it writes the A, goes straight up, and finds an N.",
                "",
                &[shot(Joins, 2.8, 5.1, 0.0)],
            ),
            beat(3.32, 0.72, "None of these rows is gold, so it never has to stop here.", "", &[shot(Joins, 5.1, 5.1, 0.0)]),
            beat(4.0, 0.59, "Every walk that comes this way writes an A and then an N.", "", &[shot(Joins, 5.1, 5.1, 0.0)]),
            beat(2.72, 1.4, "So we don't need to visit these rows one by one.", "", &[shot(Joins, 5.1, 5.1, 0.0)]),
            beat(
                9.14,
                1.12,
                "mibz2 takes the ribbon that comes in with the A's and the ribbon that goes out with the N's, and joins them into one ribbon that writes both letters.",
                "",
                &[shot(Joins, 5.1, 8.0, 0.0)],
            ),
            beat(
                5.0,
                2.82,
                "Six rows are gone, and in six places in the text, two steps have become one.",
                "One join: in six places, two steps have become one.",
                &[shot(Joins, 8.0, 12.3, 0.0)],
            ),
            beat(1.72, 0.66, "Now look at the next three rows.", "", &[shot(Joins, 12.3, 13.4, 0.0)]),
            beat(2.78, 0.86, "They end in a space and start with B.", "", &[shot(Joins, 13.4, 14.8, 0.0)]),
            beat(1.56, 2.16, "What will this join write?", "", &[shot(Joins, 14.8, 14.8, 0.0)]),
            beat(4.86, 0.82, "It writes a space and then a B, and three more rows are gone.", "", &[shot(Joins, 14.8, 17.2, 0.0)]),
            beat(2.48, 0.66, "At the next three rows, something is different.", "", &[shot(Joins, 17.2, 18.1, 0.0)]),
            beat(
                4.64,
                0.72,
                "The ribbon that comes in is three rows wide, and it writes a space and a B.",
                "",
                &[shot(Joins, 18.1, 18.9, 0.0)],
            ),
            beat(3.18, 0.5, "But the ribbon that goes out is six rows wide.", "", &[shot(Joins, 18.9, 21.4, 0.0)]),
            beat(
                9.72,
                0.52,
                "It writes an A and an N, and that pair appears six times in our text, three times after a B and three times after an N.",
                "",
                &[shot(Pairs, 0.4, 6.2, 0.0)],
            ),
            beat(2.28, 0.78, "Only the three after a B belong here.", "", &[shot(Pairs, 6.2, 8.0, 0.0)]),
            beat(
                7.56,
                1.9,
                "So mibz2 cuts the wide ribbon, joins the half that belongs here, and leaves the other half for later.",
                "",
                &[shot(Joins, 21.4, 25.0, 0.0)],
            ),
        ],
    },
    Part {
        name: "Ready",
        chapter: "The words are ready",
        lead: 2.3,
        beats: &[
            beat(
                4.72,
                11.66,
                "From here on, mibz2 repeats these moves, and you can watch the words grow.",
                "",
                &[shot(Joins, 31.3, 48.6, 11.0), shot(Joins, 48.6, 58.4, 0.0)],
            ),
            beat(3.76, 0.76, "After fourteen joins, only the six gold rows are left.", "", &[shot(Joins, 58.4, 59.6, 0.0)]),
            beat(
                5.06,
                0.52,
                "Each one has its first-return word, and the number of the gold row that comes next.",
                "",
                &[shot(Joins, 59.6, 65.5, 0.0)],
            ),
            beat(
                7.72,
                1.38,
                "A ribbon is a single entry in memory, however wide it is, so a join costs about the same for six rows as for six thousand.",
                "",
                &[shot(Joins, 59.4, 59.5, 0.0)],
            ),
            beat(
                7.44,
                2.28,
                "In the Wikidata block, one join removes about seventy rows on average, and so it takes the place of about seventy steps.",
                "",
                &[shot(Tape, 14.4, 18.2, 0.0)],
            ),
            beat(
                2.16,
                0.81,
                "This method is called first-return induction.",
                "This method is called _first-return induction_.",
                &[shot(Expand, 16.1, 17.6, 0.0)],
            ),
            beat(
                6.06,
                1.5,
                "A mathematical model of it has been proved correct with Lean, which is a program that checks proofs.",
                "",
                &[shot(Expand, 17.6, 18.6, 0.0)],
            ),
        ],
    },
    Part {
        name: "Hops",
        chapter: "Six hops",
        lead: 2.3,
        beats: &[
            beat(1.66, 0.94, "Now we can read the text.", "", &[shot(Tour, 0.0, 1.6, 0.0)]),
            beat(1.4, 0.9, "The rule is the same as before.", "", &[shot(Tour, 1.6, 4.6, 0.0)]),
            beat(
                4.98,
                0.45,
                "Start at row fourteen, follow the line down, and write what you find there.",
                "",
                &[shot(Tour, 4.6, 5.6, 0.0)],
            ),
            beat(4.4, 1.08, "This time it is a whole first-return word, and it brings us to row two.", "", &[shot(Tour, 5.6, 7.05, 0.0)]),
            beat(1.42, 5.16, "That was one hop.", "", &[shot(Tour, 7.05, 7.1, 1.6), shot(Tour, 7.1, 10.4, 0.0)]),
            beat(3.58, 0.87, "The sixth word is the count that bzip2 wrote at the beginning.", "", &[shot(Settle, 6.9, 8.95, 0.0)]),
            beat(
                6.56,
                0.36,
                "It says that two more exclamation marks belong here, so we put them back, and the text is complete.",
                "",
                &[shot(Settle, 8.95, 10.5, 0.0)],
            ),
            beat(
                5.44,
                0.64,
                "We needed thirty-three steps before, and now it was fourteen joins and six hops.",
                "",
                &[shot(Settle, 17.0, 23.0, 0.0)],
            ),
            beat(
                6.48,
                0.64,
                "In the Wikidata block, eleven thousand joins turn almost nine hundred thousand steps into ninety thousand hops.",
                "11,215 joins turn 899,931 steps into 89,874 hops.",
                &[shot(Tape, 10.9, 15.0, 0.0)],
            ),
            beat(2.28, 0.98, "Each of those hops can still mean a wait.", "", &[shot(Tour, 14.2, 14.8, 0.0)]),
            beat(
                7.06,
                0.54,
                "So mibz2 sets off from twelve gold rows at once, and while one walk is waiting, the others move on.",
                "",
                &[shot(Tour, 14.8, 17.0, 0.0)],
            ),
            beat(4.076, 1.9, "When all of them are done, it puts their pieces in the right order.", "", &[shot(Tour, 17.0, 20.8, 0.0)]),
        ],
    },
    Part {
        name: "Save",
        chapter: "Why not ten times faster?",
        lead: 2.3,
        beats: &[
            beat(4.18, 0.89, "With ten times fewer steps, is mibz2 ten times faster?", "", &[shot(Tape, 14.9, 15.0, 0.0)]),
            beat(3.44, 0.72, "No, because the walk is only one part of the work.", "", &[shot(Work, 17.05, 17.2, 0.0)]),
            beat(4.1, 0.7, "This bar shows how one thread spends its time on the Wikidata file.", "", &[shot(Work, 17.2, 19.56, 0.0)]),
            beat(
                5.52,
                0.91,
                "The codes have to be unpacked first, and at the end, the result has to be checked.",
                "",
                &[shot(Work, 19.56, 19.68, 0.0)],
            ),
            beat(2.16, 0.9, "The joins don't make any of that shorter.", "", &[shot(Work, 19.68, 19.68, 0.0)]),
            beat(
                7.28,
                3.02,
                "And preparing and making the joins takes time as well, even a little more than following the hops and writing out the words.",
                "",
                &[shot(Work, 19.68, 22.4, 0.0)],
            ),
            beat(1.44, 1.06, "So it depends on the file.", "", &[shot(Tape, 19.0, 20.5, 0.0)]),
            beat(4.32, 0.88, "Wikidata has many long runs, so the joins are worth their time.", "", &[shot(Tape, 20.5, 21.5, 0.0)]),
            beat(
                8.14,
                0.91,
                "In ordinary written text, far more of the rows are in short runs, and there the joins would cost more than they save.",
                "",
                &[shot(Tape, 21.5, 23.5, 0.0)],
            ),
            beat(
                8.32,
                1.01,
                "In that case mibz2 visits every row after all, but it walks from thirty-two rows at once, so that the waits overlap.",
                "",
                &[shot(Tape, 23.5, 24.9, 0.0)],
            ),
            beat(3.21, 1.7, "It makes this choice for you, block by block.", "", &[shot(Tape, 24.9, 24.9, 0.0)]),
        ],
    },
    Part {
        name: "Calls",
        chapter: "Three ways to call it",
        lead: 2.3,
        beats: &[
            beat(2.54, 0.72, "What you do choose is how to hand over the file.", "", &[shot(Lanes, 0.0, 2.2, 0.0)]),
            beat(
                6.44,
                0.6,
                "A large file has many blocks, and several threads can share them, once they know where each block starts.",
                "",
                &[shot(Lanes, 2.2, 4.4, 0.0)],
            ),
            beat(
                6.22,
                0.51,
                "We'll compare three of mibz2's calls, which are the parallel reader, the in-memory reader, and decode parallel.",
                "",
                &[shot(Lanes, 4.4, 4.6, 0.0)],
            ),
            beat(
                4.66,
                0.7,
                "The parallel reader is made for a stream, where the file arrives piece by piece.",
                "",
                &[shot(Lanes, 4.7, 5.9, 0.0)],
            ),
            beat(
                5.82,
                0.46,
                "The letters in a block are stored as codes of different lengths, and nothing marks where one ends.",
                "",
                &[shot(Arrange, 21.9, 24.6, 0.0)],
            ),
            beat(3.04, 0.54, "You have to read one code to find the next.", "", &[shot(Unpack, 2.9, 5.2, 0.0)]),
            beat(
                5.72,
                0.48,
                "In this call, a single thread reads through the codes of every block, one after another.",
                "",
                &[shot(Lanes, 5.9, 7.4, 0.0)],
            ),
            beat(
                5.12,
                0.78,
                "That way it knows exactly where each block ends, and it hands the blocks to the other threads.",
                "",
                &[shot(Lanes, 7.4, 8.9, 0.0)],
            ),
            beat(4.3, 0.8, "More threads help until all of them are waiting for that one.", "", &[shot(Lanes, 8.9, 10.4, 0.0)]),
            beat(
                6.64,
                2.4,
                "On our ten-core computer, that happened at about eight threads, with a little under six gigabytes of text a second.",
                "",
                &[shot(Lanes, 10.4, 13.6, 0.0)],
            ),
            beat(
                5.08,
                0.86,
                "The in-memory reader is made for a compressed file that is already in memory as a whole.",
                "",
                &[shot(Lanes, 16.0, 16.5, 0.0)],
            ),
            beat(
                9.78,
                0.75,
                "Every block begins with the same mark, so all the threads can search for those marks at the same time, and then each one reads its own blocks.",
                "",
                &[shot(Lanes, 16.5, 17.4, 4.5), shot(Lanes, 17.4, 18.15, 3.5)],
            ),
            beat(1.76, 1.52, "Nobody has to wait for a single reader.", "", &[shot(Lanes, 18.15, 19.95, 0.0)]),
            beat(
                6.46,
                0.69,
                "mibz2 does this on Linux, with an Intel or AMD processor that has, as a rule, at least eight cores.",
                "On Linux, with an Intel or AMD processor\nand, as a rule, at least eight cores.",
                &[shot(Lanes, 19.95, 19.95, 0.0)],
            ),
            beat(2.42, 0.76, "Elsewhere, this call works like the first one.", "", &[shot(Lanes, 19.95, 19.95, 0.0)]),
            beat(
                7.28,
                2.9,
                "On our computer, with ten threads, it reached nearly eight gigabytes a second, and then all ten cores were busy.",
                "",
                &[shot(Lanes, 19.95, 21.8, 0.0)],
            ),
        ],
    },
    Part {
        name: "Choose",
        chapter: "Choosing a call",
        lead: 2.3,
        beats: &[
            beat(
                6.56,
                0.88,
                "Both of these readers give you the text piece by piece, and they use the same few pieces of memory again and again.",
                "",
                &[shot(Lanes, 25.8, 26.8, 0.0)],
            ),
            beat(4.5, 0.66, "The third call, decode parallel, gives you the whole text in one piece.", "", &[shot(Lanes, 26.8, 27.6, 0.0)]),
            beat(
                5.8,
                0.64,
                "For that it needs new memory for the whole text, and preparing new memory takes time.",
                "",
                &[shot(Lanes, 27.6, 29.15, 0.0)],
            ),
            beat(
                5.28,
                0.54,
                "It ran at about six gigabytes a second, and nothing comes back until everything is done.",
                "About 6 GB/s, and nothing until the end.",
                &[shot(Lanes, 29.15, 30.7, 0.0)],
            ),
            beat(3.6, 0.21, "So if your file arrives as a stream, use the parallel reader.", "", &[shot(Guide, 0.0, 2.3, 0.0)]),
            beat(4.24, 0.7, "If the whole file is already in memory, use the in-memory reader.", "", &[shot(Guide, 2.3, 3.75, 0.0)]),
            beat(
                4.46,
                0.88,
                "And if it is in memory and you need the whole text at once, use decode parallel.",
                "",
                &[shot(Guide, 3.75, 5.2, 0.0)],
            ),
            beat(1.06, 1.39, "These speeds are for Wikidata.", "", &[shot(Guide, 5.2, 5.2, 0.0)]),
            beat(
                4.95,
                3.5,
                "Ordinary written text is several times slower, so do measure with your own files.",
                "",
                &[shot(Guide, 5.2, 8.6, 0.0)],
            ),
        ],
    },
    Part {
        name: "Less",
        chapter: "Fewer steps",
        lead: 2.3,
        beats: &[
            beat(
                10.02,
                1.38,
                "So bzip2 sorts the rotations of a text to bring equal letters together, and an ordinary decoder has to find its way back one letter at a time.",
                "",
                &[shot(Arrange, 8.85, 12.0, 4.8), shot(Walk, 22.4, 27.0, 0.0)],
            ),
            beat(
                8.38,
                0.7,
                "mibz2 looks for the rows that travel together, and joins their ribbons until it knows everything that is written between one gold row and the next.",
                "",
                &[shot(Ribbons, 13.7, 13.8, 4.5), shot(Joins, 64.0, 65.4, 0.0)],
            ),
            beat(
                4.15,
                3.1,
                "Where runs are long, that leaves far fewer steps to wait for.",
                "Far fewer steps to wait for.",
                &[shot(Close, 0.0, 2.85, 0.0)],
            ),
        ],
    },
];

/// A shot with its place on the chapter's clock.
#[derive(Debug, Clone, Copy)]
struct Placed {
    at: f32,
    shot: Shot,
}

impl Placed {
    /// The scene's own time at `t`; its last picture once the movement is over.
    fn clock(&self, t: f32) -> f32 {
        let Shot { from, to, seconds, .. } = self.shot;
        from + (to - from) * ((t - self.at) / seconds.max(1e-3)).clamp(0.0, 1.0)
    }
}

fn placed(part: &Part, first: bool) -> Vec<Placed> {
    let mut all = Vec::new();
    let mut start = if first { 0.0 } else { CARD };
    for (i, b) in part.beats.iter().enumerate() {
        let room = b.seconds() + if i == 0 { part.lead - start } else { 0.0 };
        let given: f32 = b.shots.iter().map(|s| s.seconds).sum();
        let rest = (room - given).max(0.0);
        let own: f32 = b.shots.iter().filter(|s| s.seconds == 0.0).map(|s| s.to - s.from).sum();
        let mut at = start;
        for s in b.shots {
            let seconds = match s.seconds {
                0.0 if own > 0.0 => (s.to - s.from) * (rest / own).min(SLOWEST),
                0.0 => rest,
                fixed => fixed,
            };
            all.push(Placed { at, shot: Shot { seconds, ..*s } });
            at += seconds;
        }
        start += room;
    }
    all
}

/// A chapter of the film.
#[derive(Debug)]
pub struct Chapter {
    part: &'static Part,
    shots: Vec<Placed>,
    cues: Vec<Cue>,
    /// Its place in the film, counted from 0.
    k: usize,
    acts: Arc<Vec<Box<dyn Picture>>>,
}

pub fn chapters(acts: &Arc<Vec<Box<dyn Picture>>>) -> Vec<Chapter> {
    PARTS
        .iter()
        .enumerate()
        .map(|(k, part)| {
            let shots = placed(part, k == 0);
            let mut start = part.lead;
            let cues = part
                .beats
                .iter()
                .map(|b| {
                    let from = start;
                    start += b.seconds();
                    Cue { from, to: start, text: b.text, say: b.say, spoken: (from, from + b.spoken) }
                })
                .collect();
            Chapter { part, shots, cues, k, acts: Arc::clone(acts) }
        })
        .collect()
}

impl Chapter {
    pub fn seconds(&self) -> f32 {
        self.part.lead + self.part.beats.iter().map(Beat::seconds).sum::<f32>()
    }

    pub fn entry(&self) -> Entry {
        // Whole frames, as the renderer counts them, so that the starts of later chapters do not drift
        let seconds = (self.seconds() * Film::FPS as f32).round() / Film::FPS as f32;
        let mut cues = self.cues.clone();
        if let Some(last) = cues.last_mut() {
            last.to = last.to.min(seconds);
        }
        Entry { name: self.part.name, chapter: Some(self.part.chapter), start: 0.0, seconds, cues }
    }

    /// The scene on screen at `t`, and its picture without the caption.
    pub fn drawn(&self, t: f32) -> (&'static str, Svgr<'_>) {
        let k = self.shots.iter().rposition(|p| t >= p.at).unwrap_or(0);
        let act = &self.acts[self.shots[k].shot.scene as usize];
        (act.name(), act.picture(self.shots[k].clock(t)))
    }

    fn picture(&self, t: f32) -> Svgr<'_> {
        let k = self.shots.iter().rposition(|p| t >= p.at).unwrap_or(0);
        let now = &self.shots[k];
        let before = k.checked_sub(1).map(|k| self.shots[k].shot);
        let shown = ease(t, now.at, now.at + DISSOLVE);
        let new = self.drawn(t).1;
        match before {
            Some(b) if shown < 1.0 && (b.scene != now.shot.scene || (b.to - now.shot.from).abs() > 1e-3) => {
                let old = self.acts[b.scene as usize].picture(b.to);
                fframes::svgr!(<g>{old}<g opacity={shown}><rect width="1920" height="1080" fill={PAPER} />{new}</g></g>)
            }
            _ => new,
        }
    }
}

impl Scene for Chapter {
    fn duration(&self) -> Duration<'_> {
        Duration::Frames((self.seconds() * Film::FPS as f32).round() as usize)
    }

    fn render_frame<'a>(&'a self, frame: Frame, _ctx: &FFramesContext<'a, '_>) -> Svgr<'a> {
        let t = frame.seconds();
        let from = self.shots[0].at;
        let (come, gone) =
            (if self.k == 0 { 1.0 } else { ease(t, from, from + DISSOLVE) }, ease(t, self.seconds() - LEAVE, self.seconds()));
        let name = (come < 1.0).then(|| card(self.k + 1, self.part.chapter, ease(t, 0.0, 0.4) * (1.0 - ease(t, from - 0.1, from + 0.3))));
        // The picture leaves the lowest strip to the progress mark
        fframes::svgr!(<g>
            <g transform={format!("translate(960 0) scale({SMALLER}) translate(-960 0)")} opacity={come * (1.0 - gone)}>
                {self.picture(t)}{captions(&self.cues, t, true)}
            </g>
            {name}
            {progress(self.k, PARTS.len(), t / self.seconds(), self.part.chapter)}
        </g>)
    }

    fn name(&self) -> &'static str {
        self.part.name
    }
}
