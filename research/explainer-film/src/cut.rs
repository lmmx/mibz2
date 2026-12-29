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
    Shorter,
    Opening,
    Arrange,
    Unpack,
    Walk,
    Wait,
    Bundle,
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
    Large,
    Gain,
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
                8.36,
                0.42,
                "The ordinary way is to follow a trail from one letter to the next, and only when you have found one letter do you learn where the next one is.",
                "",
                &[shot(Opening, 0.6, 1.7, 8.2)],
            ),
            beat(
                4.98,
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
            beat(2.07, 0.31, "The first row is the text itself.", "", &[shot(Arrange, 5.35, 5.45, 0.0)]),
            beat(
                4.24,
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
                5.02,
                0.92,
                "The last column is easy to pack, because the same few letters keep coming back.",
                "",
                &[shot(Arrange, 21.5, 21.5, 0.0)],
            ),
            beat(
                5.22,
                0.9,
                "bzip2 keeps a list of the letters in use, and it stores each letter's place in that list.",
                "",
                &[shot(Front, -4.0, -2.95, 0.0)],
            ),
            beat(
                6.08,
                0.58,
                "Whenever a letter is used, it moves to the front, so a letter that was used a moment ago has a small number.",
                "",
                &[shot(Front, -2.6, -1.0, 5.5)],
            ),
            beat(
                4.4,
                0.8,
                "The decoder keeps the same list, so it can turn the numbers back into letters.",
                "",
                &[shot(Front, -0.6, 0.6, 0.0)],
            ),
            beat(
                5.9,
                0.5,
                "Counting from zero, the first number is two, and in place two there is an exclamation mark.",
                "",
                &[shot(Front, 0.95, 2.1, 0.0)],
            ),
            beat(
                6.64,
                0.73,
                "So the decoder writes an exclamation mark at the start of the last column, and moves it to the front of the list.",
                "",
                &[shot(Front, 2.1, 5.6, 0.0)],
            ),
            beat(1.2, 0.76, "The next number is three.", "", &[shot(Front, 5.6, 6.15, 0.0)]),
            beat(2.16, 0.8, "Look at the punctuation mark in place three.", "", &[shot(Front, 6.15, 6.9, 0.0)]),
            beat(1.76, 2.58, "Where will it go once we've written it?", "", &[shot(Front, 6.9, 8.5, 0.0)]),
            beat(1.14, 0.65, "Straight to the front.", "", &[shot(Front, 8.5, 10.4, 0.0)]),
            beat(4.24, 0.43, "So if we need the same mark again, we already know where to find it.", "", &[shot(Front, 10.4, 10.4, 0.0)]),
            beat(
                4.48,
                0.26,
                "When a letter repeats, bzip2 only stores how many more of it there are.",
                "",
                &[shot(Front, 10.7, 17.0, 0.0)],
            ),
            beat(
                3.2,
                0.86,
                "So a run of six N's takes up hardly any space.",
                "",
                &[shot(Front, 17.0, 21.5, 2.0), shot(Front, 21.5, 23.6, 0.0)],
            ),
            beat(
                3.44,
                0.92,
                "At the end, the decoder has the whole last column again.",
                "",
                &[shot(Front, 23.6, 30.9, 3.3), shot(Front, 30.9, 30.9, 0.0)],
            ),
            beat(4.1, 1.5, "All the right letters are there, but not in the order of the text.", "", &[shot(Front, 30.9, 30.9, 0.0)]),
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
                6.46,
                0.48,
                "A list of that size doesn't fit into the fastest memory of a processor, and the trail jumps all over it.",
                "",
                &[shot(Wait, 7.2, 9.2, 0.0)],
            ),
            beat(3.68, 0.72, "On our desktop computer, one jump took about sixty clock cycles.", "", &[shot(Wait, 9.2, 11.0, 0.0)]),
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
            beat(1.9, 0.82, "Look along the bottom of the diagram.", "", &[shot(Bundle, 0.0, 0.3, 0.0)]),
            beat(2.06, 0.9, "This is the last column of our sorted table.", "", &[shot(Bundle, 0.3, 2.2, 0.0)]),
            beat(3.06, 2.96, "Can you find six N's standing side by side?", "", &[shot(Bundle, 2.2, 3.8, 3.5)]),
            beat(1.8, 0.8, "Follow their lines back up to the top.", "", &[shot(Bundle, 4.0, 5.2, 0.0)]),
            beat(3.48, 0.8, "The six N's are neighbours there too, and they're in the same order.", "", &[shot(Bundle, 5.2, 7.1, 0.0)]),
            beat(3.16, 0.66, "We can draw all six lines together as one ribbon.", "", &[shot(Bundle, 7.2, 9.0, 0.0)]),
            beat(1.2, 0.66, "Now try the letter A.", "", &[shot(Groups, 0.0, 1.0, 0.0)]),
            beat(2.42, 0.78, "All twelve A's sit together at the top.", "", &[shot(Groups, 1.0, 3.0, 0.0)]),
            beat(1.06, 2.16, "Where do their lines land?", "", &[shot(Groups, 3.0, 3.0, 0.0)]),
            beat(
                5.04,
                0.8,
                "At the bottom, we have three A's together, then another three, and finally six.",
                "",
                &[shot(Groups, 3.2, 5.6, 0.0)],
            ),
            beat(1.22, 0.75, "So we'll need three ribbons.", "", &[shot(Groups, 6.2, 8.9, 0.0)]),
            beat(1.5, 0.8, "It takes work to make a ribbon.", "", &[shot(Groups, 8.9, 8.9, 0.0)]),
            beat(3.0, 0.92, "We want enough lines in each one to make that work worthwhile.", "", &[shot(Groups, 8.9, 8.9, 0.0)]),
            beat(
                6.4,
                0.98,
                "For our little example, we'll make a ribbon whenever we find three or more matching characters together along the bottom.",
                "",
                &[shot(Bundle, 9.8, 12.7, 0.0)],
            ),
            beat(1.46, 1.28, "Six lines are still on their own.", "", &[shot(Bundle, 12.8, 14.0, 0.0)]),
            beat(3.41, 2.1, "What happens to the rows where those lines land?", "", &[shot(Bundle, 14.0, 15.0, 0.0)]),
        ],
    },
    Part {
        name: "Keep",
        chapter: "Which rows do we keep?",
        lead: 2.3,
        beats: &[
            beat(1.64, 0.84, "Remember the list in memory?", "", &[shot(Wait, 2.3, 2.35, 0.0)]),
            beat(2.16, 0.85, "At the moment, there's an entry for every row.", "", &[shot(Wait, 2.35, 2.35, 0.0)]),
            beat(3.88, 0.9, "Each entry holds one letter, and the number of the row to visit next.", "", &[shot(Wait, 4.28, 4.28, 0.0)]),
            beat(1.58, 1.42, "What would a shorter list look like?", "", &[shot(Wait, 2.35, 2.35, 0.0)]),
            beat(2.68, 0.82, "Let's try a shortcut, starting at row fourteen.", "", &[shot(Shorter, 0.0, 1.2, 0.0)]),
            beat(3.24, 0.66, "Suppose we put the first nine characters together in one entry.", "", &[shot(Shorter, 1.4, 2.9, 0.0)]),
            beat(1.94, 0.82, "That takes us all the way to row two.", "", &[shot(Shorter, 3.0, 4.2, 0.0)]),
            beat(2.6, 0.72, "We'd still look up row fourteen to begin the hop.", "", &[shot(Shorter, 4.6, 5.4, 0.0)]),
            beat(2.86, 0.42, "Then we'd look up row two to start the next one.", "", &[shot(Shorter, 5.6, 6.4, 0.0)]),
            beat(
                5.52,
                0.96,
                "We could skip the eight lookups in between, because we've already got all their characters.",
                "",
                &[shot(Shorter, 6.6, 8.2, 0.0)],
            ),
            beat(
                3.7,
                1.4,
                "A row that still has its own entry in the shorter list is called a kept row.",
                "A [kept row] has its own entry in the shorter list.",
                &[shot(Shorter, 8.4, 9.2, 0.0)],
            ),
            beat(1.64, 0.74, "We'll mark those rows in gold.", "", &[shot(Shorter, 9.4, 10.4, 0.0)]),
            beat(2.54, 0.78, "So why keep row two and skip row five?", "", &[shot(Shorter, 10.75, 12.0, 0.0)]),
            beat(1.66, 1.26, "They both start with a space.", "", &[shot(Shorter, 12.2, 13.0, 0.0)]),
            beat(1.32, 0.78, "Look at the bottom of row five.", "", &[shot(Shorter, 13.4, 14.05, 0.0)]),
            beat(2.12, 0.78, "The letter A belongs to a group of three.", "", &[shot(Shorter, 14.4, 15.2, 0.0)]),
            beat(2.52, 0.4, "That gives us a ribbon coming into row five.", "", &[shot(Shorter, 15.4, 16.3, 0.0)]),
            beat(3.18, 0.78, "We can join it to the path out, and go straight through.", "", &[shot(Shorter, 16.4, 18.4, 0.0)]),
            beat(2.32, 1.12, "Now look at the punctuation mark at the bottom of row two.", "", &[shot(Shorter, 19.0, 19.65, 0.0)]),
            beat(1.96, 0.82, "There are only two of those marks together.", "", &[shot(Shorter, 20.0, 21.0, 0.0)]),
            beat(
                5.42,
                0.44,
                "A join costs about the same however many lines are in the ribbon, and for two lines it isn't worth it.",
                "",
                &[shot(Shorter, 21.0, 21.0, 0.0)],
            ),
            beat(1.66, 0.58, "So row two keeps its own entry.", "", &[shot(Shorter, 21.4, 22.4, 0.0)]),
            beat(
                5.16,
                0.68,
                "In our example, we keep every row where the bottom character stands alone or comes in a pair.",
                "",
                &[shot(Shorter, 23.0, 24.3, 0.0)],
            ),
            beat(
                4.46,
                0.4,
                "The starting row always gets an entry of its own, whatever is at the bottom.",
                "",
                &[shot(Shorter, 24.6, 25.2, 0.0)],
            ),
            beat(1.54, 1.62, "That leaves six stops.", "", &[shot(Shorter, 25.3, 27.6, 0.0)]),
            beat(2.9, 1.5, "Now let's see exactly what goes into the first entry.", "", &[shot(Shorter, 27.6, 27.6, 0.0)]),
        ],
    },
    Part {
        name: "FirstReturn",
        chapter: "The first return",
        lead: 2.3,
        beats: &[
            beat(1.34, 0.98, "Let's check that shortcut.", "", &[shot(Return, 0.0, 0.35, 0.0)]),
            beat(
                4.64,
                1.88,
                "Starting at row fourteen, follow the ordinary walk, one step at a time.",
                "",
                &[shot(Return, 0.35, 0.8, 1.6), shot(Return, 0.8, 3.4, 0.0)],
            ),
            beat(2.76, 0.85, "Watch for the first gold row we reach after we leave.", "", &[shot(Return, 3.4, 3.7, 0.0)]),
            beat(1.0, 0.62, "We've reached row two.", "", &[shot(Return, 3.7, 4.6, 0.0)]),
            beat(0.92, 0.49, "Look at what we've written.", "", &[shot(Words, 0.0, 0.8, 0.0)]),
            beat(
                4.64,
                0.64,
                "It's the phrase \"a banana\", including the punctuation mark immediately after it.",
                "",
                &[shot(Words, 0.8, 0.8, 0.0)],
            ),
            beat(1.64, 0.58, "That's nine characters in all.", "", &[shot(Words, 1.4, 2.0, 0.0)]),
            beat(2.34, 0.3, "This is our first return to a gold row.", "", &[shot(Words, 2.4, 2.8, 0.0)]),
            beat(2.94, 1.0, "We started at fourteen and arrived at two.", "", &[shot(Words, 2.8, 3.4, 0.0)]),
            beat(3.18, 0.86, "Returning just means we've reached one of the gold rows again.", "", &[shot(Words, 3.4, 3.4, 0.0)]),
            beat(
                4.5,
                0.56,
                "We call the piece of text we wrote on the way a first-return word.",
                "A _first-return word_: the text from one gold row to the next.",
                &[shot(Words, 3.8, 4.4, 0.0)],
            ),
            beat(3.62, 0.52, "So the entry for row fourteen gives us two things.", "", &[shot(Words, 4.6, 5.58, 0.0)]),
            beat(
                5.72,
                0.74,
                "It holds the nine characters to write, and the number of the next row to visit, which is row two.",
                "",
                &[shot(Words, 5.58, 7.0, 0.0)],
            ),
            beat(1.76, 0.48, "What about the space that comes next?", "", &[shot(Words, 7.4, 8.0, 0.0)]),
            beat(1.36, 2.12, "Which hop writes it?", "", &[shot(Words, 8.0, 8.0, 0.0)]),
            beat(3.24, 1.42, "The hop from row two writes that space and takes us to row thirteen.", "", &[shot(Words, 8.6, 10.05, 0.0)]),
            beat(2.46, 0.86, "A single space can be a whole first-return word.", "", &[shot(Words, 10.2, 10.8, 0.0)]),
            beat(2.9, 1.14, "We found that first word by taking all nine steps.", "", &[shot(Words, 11.6, 12.3, 0.0)]),
            beat(3.67, 1.9, "If the decoder has to do that anyway, where's the saving?", "", &[shot(Words, 12.3, 12.3, 0.0)]),
        ],
    },
    Part {
        name: "Joining",
        chapter: "Joining two ribbons",
        lead: 2.3,
        beats: &[
            beat(2.98, 0.94, "The decoder can build several pieces of text at once.", "", &[shot(Return, 13.0, 17.0, 0.0)]),
            beat(3.34, 0.94, "Let's see how it does that using just the two outside columns.", "", &[shot(Joins, 0.0, 0.05, 0.0)]),
            beat(1.86, 0.68, "Look at the six rows on the far right.", "", &[shot(Joins, 0.3, 0.9, 0.0)]),
            beat(1.58, 0.56, "Each ends with the letter A.", "", &[shot(Joins, 0.9, 0.9, 0.0)]),
            beat(4.8, 2.66, "If we follow a line down to one of those A's, what will we write next?", "", &[shot(Joins, 0.9, 1.2, 0.0)]),
            beat(2.52, 0.84, "At the top of that row is the letter N.", "", &[shot(Joins, 1.3, 1.75, 0.0)]),
            beat(1.9, 0.92, "So we'll write the A and then the N.", "", &[shot(Joins, 1.75, 3.0, 0.0)]),
            beat(1.46, 0.75, "Now look at the other five rows.", "", &[shot(Joins, 3.0, 3.4, 0.0)]),
            beat(1.75, 0.41, "Every one of them gives us the same pair.", "", &[shot(Joins, 3.4, 5.25, 0.0)]),
            beat(
                4.14,
                0.76,
                "We can pass straight through all six rows because none of them is a gold stop.",
                "",
                &[shot(Joins, 5.25, 5.25, 0.0)],
            ),
            beat(3.02, 0.61, "One ribbon brings us in, and another takes us out.", "", &[shot(Joins, 5.25, 5.25, 0.0)]),
            beat(1.58, 0.52, "We can join the two ribbons.", "", &[shot(Joins, 5.25, 8.0, 0.0)]),
            beat(2.08, 1.24, "One join has given us six shortcuts.", "One join gives six shortcuts.", &[shot(Joins, 8.0, 9.6, 0.0)]),
            beat(1.68, 0.58, "Each shortcut writes two letters.", "", &[shot(Joins, 9.6, 12.2, 0.0)]),
            beat(2.12, 0.76, "Now look at the three rows just to the left.", "", &[shot(Joins, 12.4, 13.15, 0.0)]),
            beat(2.56, 0.82, "They end in a space and start with the letter B.", "", &[shot(Joins, 13.15, 13.4, 0.0)]),
            beat(1.34, 2.46, "What will the next join write?", "", &[shot(Joins, 13.4, 13.4, 0.0)]),
            beat(2.06, 0.74, "A space followed by the letter B.", "", &[shot(Joins, 13.4, 14.7, 0.0)]),
            beat(3.86, 0.96, "Follow those three paths down to the B's, and straight up.", "", &[shot(Joins, 14.7, 17.2, 0.0)]),
            beat(2.36, 0.86, "They lead into the ribbon that writes the A and the N.", "", &[shot(Joins, 17.3, 17.95, 0.0)]),
            beat(1.5, 0.76, "That ribbon has six paths.", "", &[shot(Joins, 18.9, 19.5, 0.0)]),
            beat(1.4, 2.3, "How many of the six do we need?", "", &[shot(Joins, 19.5, 20.6, 0.0)]),
            beat(0.72, 0.94, "Only three.", "", &[shot(Joins, 20.6, 20.6, 0.0)]),
            beat(2.0, 0.62, "We split the wide ribbon down the middle.", "", &[shot(Joins, 20.6, 21.8, 0.0)]),
            beat(
                4.02,
                0.88,
                "We join the three paths that line up, and leave the other three for later.",
                "",
                &[shot(Joins, 21.8, 25.0, 0.0)],
            ),
            beat(
                5.84,
                2.1,
                "Each of the three new paths now writes a space followed by the first three letters of banana.",
                "",
                &[shot(Joins, 25.1, 28.0, 0.0)],
            ),
        ],
    },
    Part {
        name: "Ready",
        chapter: "What goes in each entry?",
        lead: 2.3,
        beats: &[
            beat(
                7.02,
                0.68,
                "Every time we join two paths, we keep the characters from both, in the order the ordinary walk would have written them.",
                "",
                &[shot(Joins, 31.3, 33.6, 0.0)],
            ),
            beat(3.86, 4.76, "The three paths that we left for later are joined in the same way.", "", &[shot(Joins, 33.6, 42.4, 0.0)]),
            beat(2.48, 0.54, "Watch what happens when a path reaches a gold row.", "", &[shot(Joins, 42.5, 45.2, 0.0)]),
            beat(2.68, 5.82, "That's where one hop ends and the next begins.", "", &[shot(Joins, 45.2, 58.6, 0.0)]),
            beat(1.62, 0.83, "Now all six entries are ready.", "", &[shot(Joins, 58.6, 61.3, 0.0)]),
            beat(
                4.12,
                0.58,
                "It took fourteen joins, and we never had to follow the walk to make them.",
                "",
                &[shot(Joins, 61.3, 61.4, 0.0)],
            ),
            beat(2.36, 1.88, "Let's check the entry for our starting row.", "", &[shot(Expand, 0.0, 1.0, 0.0)]),
            beat(
                4.94,
                0.66,
                "It gives us the nine characters we found earlier, and it sends us to row two.",
                "",
                &[shot(Expand, 1.0, 3.6, 0.0)],
            ),
            beat(2.24, 1.3, "Both answers agree with the ordinary walk.", "", &[shot(Expand, 3.6, 10.9, 0.0)]),
            beat(
                3.58,
                1.0,
                "This way of building a shorter walk is called first-return induction.",
                "This method is called _first-return induction_.",
                &[shot(Expand, 10.9, 10.9, 0.0)],
            ),
            beat(
                5.96,
                0.86,
                "There is a mathematical proof that a join never changes what the walk writes, or where it goes next.",
                "Joining changes neither what the walk writes nor where it goes.",
                &[shot(Expand, 16.1, 17.6, 0.0)],
            ),
            beat(2.3, 0.74, "A program called Lean has checked that proof.", "", &[shot(Expand, 17.6, 17.6, 0.0)]),
            beat(3.85, 1.5, "It is about the method, and not about every line of the decoder.", "", &[shot(Expand, 17.6, 17.6, 0.0)]),
        ],
    },
    Part {
        name: "Hops",
        chapter: "Six hops",
        lead: 2.3,
        beats: &[
            beat(
                3.0,
                1.04,
                "Let's read our text using just the six gold rows.",
                "Each word stands under the row it leads to.",
                &[shot(Tour, 1.6, 4.6, 0.0)],
            ),
            beat(3.48, 0.76, "The first hop starts at row fourteen and takes us to row two.", "", &[shot(Tour, 4.6, 7.05, 0.0)]),
            beat(1.7, 2.92, "The second writes a single space.", "", &[shot(Tour, 7.05, 8.35, 0.0)]),
            beat(1.8, 3.24, "Now follow the remaining four hops.", "", &[shot(Tour, 8.35, 9.95, 0.0)]),
            beat(
                4.38,
                1.38,
                "Watch for the count that bzip2 wrote when it shortened the exclamation marks.",
                "",
                &[shot(Tour, 9.95, 9.95, 2.2), shot(Settle, 6.9, 8.6, 0.0)],
            ),
            beat(0.74, 0.74, "There's the count.", "", &[shot(Settle, 8.6, 9.5, 0.0)]),
            beat(2.36, 2.22, "It tells us to write two more exclamation marks.", "", &[shot(Settle, 9.5, 10.6, 0.0)]),
            beat(3.24, 0.74, "That gives us all six, and our original text is back.", "", &[shot(Settle, 10.6, 11.0, 0.0)]),
            beat(1.92, 0.72, "The ordinary walk took thirty-three steps.", "", &[shot(Settle, 17.0, 19.3, 0.0)]),
            beat(2.8, 0.72, "We did some work in advance, making fourteen joins.", "", &[shot(Settle, 19.5, 20.9, 0.0)]),
            beat(2.52, 2.5, "Then the walk itself took just six hops.", "", &[shot(Settle, 21.0, 23.0, 0.0)]),
        ],
    },
    Part {
        name: "Real",
        chapter: "A block from Wikidata",
        lead: 2.3,
        beats: &[
            beat(2.96, 1.0, "How much of the walk can we save on a much larger block?", "", &[shot(Large, 0.0, 1.2, 0.0)]),
            beat(2.12, 1.2, "This is one block from a Wikidata file.", "", &[shot(Large, 1.2, 1.2, 0.0)]),
            beat(1.98, 2.34, "It has nearly nine hundred thousand rows.", "", &[shot(Large, 1.4, 2.2, 0.0)]),
            beat(3.32, 2.28, "As before, gold marks the rows that keep their own entries.", "", &[shot(Large, 2.4, 4.2, 0.0)]),
            beat(
                5.02,
                0.82,
                "For the banana example, we made ribbons as soon as we found three matching characters together.",
                "",
                &[shot(Large, 4.5, 6.4, 0.0)],
            ),
            beat(2.66, 0.88, "We chose three so we could see the method at work.", "", &[shot(Large, 6.4, 6.4, 0.0)]),
            beat(3.06, 0.36, "For real files, mibz2 asks for more.", "", &[shot(Large, 6.4, 6.6, 0.0)]),
            beat(
                4.36,
                0.78,
                "It only makes a ribbon where at least seventeen matching characters stand together.",
                "",
                &[shot(Large, 7.0, 8.6, 0.0)],
            ),
            beat(3.62, 0.79, "With that rule, our little example wouldn't have had any ribbons at all.", "", &[shot(Large, 9.0, 9.8, 0.0)]),
            beat(3.96, 0.86, "But in this block, about nine out of every ten rows belong to ribbons.", "", &[shot(Large, 10.6, 11.8, 0.0)]),
            beat(2.54, 1.34, "That leaves just one in ten as a separate stop.", "", &[shot(Large, 12.2, 14.4, 0.0)]),
            beat(
                5.26,
                0.82,
                "So the walk goes from nearly nine hundred thousand steps to about ninety thousand hops.",
                "",
                &[shot(Large, 15.4, 16.2, 0.0)],
            ),
            beat(2.98, 1.52, "It took about eleven thousand joins to prepare those hops.", "", &[shot(Large, 17.4, 18.4, 0.0)]),
            beat(
                4.48,
                0.82,
                "A single join can help thousands of paths at once when the ribbons are wide enough.",
                "",
                &[shot(Large, 19.4, 20.0, 0.0)],
            ),
            beat(3.06, 1.16, "Each hop can still leave the processor waiting for the next row.", "", &[shot(Wait, 9.2, 11.0, 0.0)]),
            beat(2.38, 0.74, "But a walk doesn't have to begin at the start of the text.", "", &[shot(Tour, 14.2, 14.8, 0.0)]),
            beat(
                4.66,
                0.58,
                "It can set off from any gold row, and write a different piece of the text from there.",
                "",
                &[shot(Tour, 14.8, 17.0, 0.0)],
            ),
            beat(3.2, 2.14, "So on this block, one thread takes turns with twelve walks.", "", &[shot(Tour, 17.0, 18.6, 0.0)]),
            beat(
                3.54,
                0.84,
                "While one of them waits for a reply from memory, the others can move ahead.",
                "",
                &[shot(Tour, 18.6, 20.0, 0.0)],
            ),
            beat(2.91, 1.5, "At the end, their pieces are put in the right order.", "", &[shot(Tour, 20.0, 20.8, 0.0)]),
        ],
    },
    Part {
        name: "Save",
        chapter: "Where does the time go?",
        lead: 2.3,
        beats: &[
            beat(
                4.76,
                1.0,
                "On the Wikidata block, the shorter walk needs about a tenth as many steps.",
                "",
                &[shot(Large, 16.2, 16.3, 0.0)],
            ),
            beat(2.32, 1.8, "Does that make the whole decoder ten times faster?", "", &[shot(Large, 16.3, 16.3, 0.0)]),
            beat(0.26, 0.81, "No.", "", &[shot(Large, 16.3, 16.3, 0.0)]),
            beat(2.86, 0.88, "The decoder still has to unpack the data and check the result.", "", &[shot(Large, 16.3, 16.3, 0.0)]),
            beat(2.5, 0.7, "And there's a cost to building the shorter walk in the first place.", "", &[shot(Large, 17.4, 18.4, 0.0)]),
            beat(
                3.68,
                2.44,
                "This bar shows where one thread spent its time decoding the Wikidata file.",
                "",
                &[shot(Work, 17.05, 19.56, 0.0)],
            ),
            beat(1.88, 1.6, "Find the part where it prepares the shortcuts.", "", &[shot(Work, 19.56, 19.95, 0.0)]),
            beat(
                5.23,
                0.37,
                "Now compare it with the time spent following the hops and writing the text.",
                "",
                &[shot(Work, 20.1, 20.5, 0.0)],
            ),
            beat(
                4.36,
                1.04,
                "On this test, preparing the shortcuts actually took a little longer than using them.",
                "",
                &[shot(Work, 20.6, 21.6, 0.0)],
            ),
            beat(1.48, 0.62, "Even so, it was worth it.", "", &[shot(Gain, 0.0, 0.1, 0.0)]),
            beat(
                7.92,
                2.3,
                "When mibz2 first began to use this method, it decoded the Wikidata file seven to eleven percent faster, on eight threads or more.",
                "",
                &[shot(Gain, 0.1, 2.6, 0.0)],
            ),
            beat(1.24, 0.78, "So when is it worth doing?", "", &[shot(Gain, 2.6, 2.6, 0.0)]),
            beat(3.88, 0.88, "On Wikidata, long runs let each join help many paths.", "", &[shot(Tape, 20.0, 20.5, 0.0)]),
            beat(2.86, 0.64, "In ordinary prose, the runs are often much shorter.", "", &[shot(Tape, 20.5, 21.5, 0.0)]),
            beat(2.43, 0.39, "Too many rows would still need their own entries.", "", &[shot(Tape, 21.5, 21.5, 0.0)]),
            beat(
                7.62,
                0.54,
                "In that case, mibz2 can visit every row and overlap the waits by following several paths at once.",
                "",
                &[shot(Tape, 21.5, 23.5, 0.0)],
            ),
            beat(2.88, 1.5, "It chooses how to handle each block for you.", "", &[shot(Tape, 23.5, 24.9, 0.0)]),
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
                6.7,
                3.48,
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
            beat(3.71, 0.39, "So if your file arrives as a stream, use the parallel reader.", "", &[shot(Guide, 0.0, 2.3, 0.0)]),
            beat(3.74, 0.7, "If the whole file is already in memory, use the in-memory reader.", "", &[shot(Guide, 2.3, 3.75, 0.0)]),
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
            beat(2.78, 0.82, "Remember the first nine characters of our little text?", "", &[shot(Words, 0.5, 1.9, 0.0)]),
            beat(2.64, 0.82, "The ordinary walk needed nine steps to write them.", "", &[shot(Return, 0.6, 3.75, 0.0)]),
            beat(
                6.4,
                0.72,
                "With the shorter list, one hop wrote all nine and left us in exactly the same place, ready to write the space.",
                "",
                &[shot(Words, 5.2, 8.0, 0.0)],
            ),
            beat(3.74, 0.76, "That's what mibz2 gains when long runs let it join many paths at once.", "", &[shot(Joins, 3.0, 5.0, 0.0)]),
            beat(
                4.62,
                2.9,
                "We get every character back, with fewer trips to memory to find out what comes next.",
                "",
                &[shot(Close, 0.9, 2.85, 0.0)],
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
