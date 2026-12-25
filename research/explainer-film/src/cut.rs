//! The cut: which picture is on screen at each moment, what the narrator says over it, and when nobody speaks.
//!
//! The scenes draw their own clocks. A [`Shot`] runs a stretch of one of them at a chosen pace, or holds a picture, so
//! the film can wait for the viewer without a scene being drawn again. The times are those of the recorded voice.

use crate::Film;
use crate::kit::act::{Entry, Picture};
use crate::kit::caption::{Cue, captions};
use crate::kit::frame::heading;
use crate::kit::look::PAPER;
use crate::kit::time::ease;
use Which::*;
use fframes::{Duration, FFramesContext, Frame, Scene, Svgr, Video};
use std::sync::Arc;

/// The scenes, in the order of [`crate::acts`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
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
/// One picture gives way to another that does not continue it.
const DISSOLVE: f32 = 0.5;
/// From the start of a chapter to its first word.
pub const LEAD: f32 = 0.4;

/// One line of the narrator, the silence after it, and what is seen meanwhile.
#[derive(Debug)]
pub struct Beat {
    pub say: &'static str,
    pub spoken: f32,
    pub pause: f32,
    /// The caption, and when it comes.
    pub text: &'static str,
    pub after: f32,
    pub shots: &'static [Shot],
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
    pub beats: &'static [Beat],
}

pub const PARTS: &[Part] = &[
    Part {
        name: "Promise",
        chapter: "The promise",
        beats: &[
            Beat {
                say: "When bzip2 compresses a file, it first shuffles the letters, so that equal ones end up side by side, where they pack into very little space.",
                spoken: 9.38,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Opening, 0.0, 0.6, 0.0)],
            },
            Beat {
                say: "To get the file back, that shuffle has to be undone, and the ordinary way is to follow a trail through memory, where each letter tells you where to find the next.",
                spoken: 11.49,
                pause: 0.75,
                text: "",
                after: 0.0,
                shots: &[shot(Opening, 0.6, 0.6, 0.0)],
            },
            Beat {
                say: "For this little text, that takes thirty-three steps, each waiting for the one before.",
                spoken: 5.14,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Opening, 0.6, 4.4, 0.0)],
            },
            Beat {
                say: "But some stretches of the trail run side by side, and mibz2 joins those together before it sets off.",
                spoken: 6.91,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Opening, 4.4, 4.4, 0.0)],
            },
            Beat {
                say: "After that, six hops are enough.",
                spoken: 2.32,
                pause: 1.30,
                text: "",
                after: 0.0,
                shots: &[shot(Opening, 4.4, 7.3, 0.0)],
            },
            Beat {
                say: "We'll see how it works, when it pays, and which of mibz2's calls will suit your own program best.",
                spoken: 6.91,
                pause: 0.80,
                text: "",
                after: 0.0,
                shots: &[shot(Opening, 7.3, 7.3, 0.0), shot(Opening, 7.3, 9.0, 1.7)],
            },
        ],
    },
    Part {
        name: "Sort",
        chapter: "Sorting the rotations",
        beats: &[
            Beat {
                say: "This is the text we'll use throughout.",
                spoken: 2.67,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Arrange, 0.0, 0.8, 0.0)],
            },
            Beat {
                say: "bzip2 begins by shortening long repeats, so these six exclamation marks become four, and a count of two more.",
                spoken: 6.91,
                pause: 0.75,
                text: "",
                after: 0.0,
                shots: &[shot(Arrange, 0.8, 4.9, 0.0)],
            },
            Beat {
                say: "Next, picture a square table.",
                spoken: 1.96,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Arrange, 4.9, 5.35, 0.0)],
            },
            Beat {
                say: "The first row is the text itself.",
                spoken: 2.67,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Arrange, 5.35, 5.45, 0.0)],
            },
            Beat {
                say: "The second is the text rotated by one place, so its first letter has gone round to the back.",
                spoken: 6.91,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Arrange, 5.45, 7.0, 0.0)],
            },
            Beat {
                say: "Each new row is rotated by one more, until every letter has had its turn at the front.",
                spoken: 6.55,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Arrange, 7.0, 8.85, 0.0)],
            },
            Beat {
                say: "Then the rows are sorted, like words in a dictionary.",
                spoken: 3.73,
                pause: 1.25,
                text: "",
                after: 0.0,
                shots: &[shot(Arrange, 8.85, 12.0, 0.0)],
            },
            Beat {
                say: "This is the Burrows-Wheeler transform, and the reason for doing it is the last column.",
                spoken: 5.49,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Arrange, 12.0, 12.0, 0.0)],
            },
            Beat {
                say: "Look at the rows that start with the letter N.",
                spoken: 3.73,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Arrange, 12.0, 13.2, 0.0)],
            },
            Beat {
                say: "Because every row is a rotation, the letter at its end is the one that comes just before its start in the text, and in the word banana, that's always an A.",
                spoken: 11.49,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Arrange, 13.2, 15.6, 0.0)],
            },
            Beat {
                say: "So all six of these rows end in A, and the column has six of them in a run.",
                spoken: 6.91,
                pause: 0.75,
                text: "",
                after: 0.0,
                shots: &[shot(Arrange, 15.6, 16.9, 0.0)],
            },
            Beat {
                say: "bzip2 keeps only that last column, and the number of the row where the original text ended up: fourteen.",
                spoken: 6.91,
                pause: 0.50,
                text: "Store only the last column, and the number 14.",
                after: 0.0,
                shots: &[shot(Arrange, 16.9, 21.5, 0.0)],
            },
            Beat {
                say: "Remarkably, that's enough to rebuild everything else.",
                spoken: 2.67,
                pause: 1.60,
                text: "",
                after: 0.0,
                shots: &[shot(Arrange, 21.5, 21.5, 0.0)],
            },
        ],
    },
    Part {
        name: "Pack",
        chapter: "Packing the column",
        beats: &[
            Beat {
                say: "Runs are cheap to store.",
                spoken: 1.96,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Arrange, 21.5, 21.6, 0.0)],
            },
            Beat {
                say: "These thirty-three bytes pack into just sixty-six bits, plus the tables needed to read them.",
                spoken: 5.49,
                pause: 0.75,
                text: "Runs of equal letters pack into 66 bits.",
                after: 0.0,
                shots: &[shot(Arrange, 21.6, 24.6, 0.0)],
            },
            Beat {
                say: "To unpack them, the decoder keeps a list of the letters in use, with the latest one always at the front.",
                spoken: 7.61,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Unpack, 0.0, 2.9, 0.0)],
            },
            Beat {
                say: "Most codes give a place in that list.",
                spoken: 3.02,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Unpack, 2.9, 2.9, 0.0)],
            },
            Beat {
                say: "This one says place two, so the letter there is written out, and moves to the front.",
                spoken: 6.20,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Unpack, 2.9, 5.2, 0.0)],
            },
            Beat {
                say: "The next says place three: that's a comma, and now the comma goes to the front.",
                spoken: 5.85,
                pause: 0.75,
                text: "",
                after: 0.0,
                shots: &[shot(Unpack, 5.2, 10.4, 0.0)],
            },
            Beat {
                say: "A letter that repeats is already at the front, so two special codes simply count how many more of it to write.",
                spoken: 7.96,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Unpack, 10.4, 14.7, 0.0)],
            },
            Beat {
                say: "That's how a run of six N's takes only three codes.",
                spoken: 4.08,
                pause: 1.00,
                text: "",
                after: 0.0,
                shots: &[shot(Unpack, 14.7, 19.1, 0.0)],
            },
            Beat {
                say: "By the end, we have the last column again: all the right letters, but still in the shuffled order.",
                spoken: 6.91,
                pause: 1.60,
                text: "",
                after: 0.0,
                shots: &[shot(Unpack, 26.0, 29.0, 0.0)],
            },
        ],
    },
    Part {
        name: "Trail",
        chapter: "Following the trail",
        beats: &[
            Beat {
                say: "So how can one column give back the whole text?",
                spoken: 2.48,
                pause: 0.88,
                text: "",
                after: 0.0,
                shots: &[shot(Walk, 0.0, 0.5, 0.0)],
            },
            Beat {
                say: "If we sort its letters, we get the first column of the table as well.",
                spoken: 3.58,
                pause: 0.65,
                text: "",
                after: 0.0,
                shots: &[shot(Walk, 0.5, 5.9, 0.0)],
            },
            Beat {
                say: "Now we know how every row starts, and how it ends.",
                spoken: 3.04,
                pause: 0.89,
                text: "",
                after: 0.0,
                shots: &[shot(Walk, 5.9, 5.9, 0.0)],
            },
            Beat {
                say: "To connect them, take the three rows that end in B.",
                spoken: 2.85,
                pause: 0.77,
                text: "",
                after: 0.0,
                shots: &[shot(Walk, 5.9, 10.6, 0.0)],
            },
            Beat {
                say: "They're already in order, and if we rotate each one, so that its B moves round to the front, what follows the B hasn't changed, so they stay in order.",
                spoken: 8.83,
                pause: 0.74,
                text: "",
                after: 0.0,
                shots: &[shot(Walk, 10.6, 12.3, 0.0)],
            },
            Beat {
                say: "The first B in one column is the first B in the other, and the same goes for every letter.",
                spoken: 4.79,
                pause: 0.72,
                text: "Equal letters keep their order.",
                after: 0.0,
                shots: &[shot(Walk, 12.3, 15.0, 0.0)],
            },
            Beat {
                say: "That gives us these lines, each linking a letter at the top to the very same letter below.",
                spoken: 4.80,
                pause: 0.67,
                text: "",
                after: 0.0,
                shots: &[shot(Walk, 15.0, 15.0, 0.0)],
            },
            Beat { say: "Now we can walk.", spoken: 1.00, pause: 0.76, text: "", after: 0.0, shots: &[shot(Walk, 15.0, 15.7, 0.0)] },
            Beat {
                say: "Start at row fourteen, follow its line down, and write the letter: an A.",
                spoken: 5.58,
                pause: 0.74,
                text: "",
                after: 0.0,
                shots: &[shot(Walk, 15.7, 20.3, 0.0)],
            },
            Beat {
                say: "Straight above it is the letter that comes next in the text, so go up, and follow that line down.",
                spoken: 5.69,
                pause: 0.60,
                text: "",
                after: 0.0,
                shots: &[shot(Walk, 20.3, 22.4, 0.0)],
            },
            Beat { say: "It's a space.", spoken: 0.80, pause: 0.84, text: "", after: 0.0, shots: &[shot(Walk, 22.4, 23.1, 0.0)] },
            Beat {
                say: "Up again, and down, and we have a B.",
                spoken: 2.84,
                pause: 0.74,
                text: "",
                after: 0.0,
                shots: &[shot(Walk, 23.1, 24.5, 0.0)],
            },
            Beat {
                say: "After thirty-three steps, every row has been visited once, and the text is back in order.",
                spoken: 5.51,
                pause: 2.80,
                text: "33 steps write all 33 bytes, in order.",
                after: 4.4,
                shots: &[shot(Walk, 24.5, 31.1, 4.4), shot(Walk, 31.1, 32.5, 0.0)],
            },
        ],
    },
    Part {
        name: "Slow",
        chapter: "Why it's slow",
        beats: &[
            Beat {
                say: "In memory, this is a single table, where each row holds one letter, and the number of the row to visit next.",
                spoken: 7.47,
                pause: 0.73,
                text: "",
                after: 0.0,
                shots: &[shot(Wait, 0.0, 6.3, 0.0)],
            },
            Beat {
                say: "But a real block has around nine hundred thousand rows.",
                spoken: 3.20,
                pause: 0.74,
                text: "",
                after: 0.0,
                shots: &[shot(Wait, 6.3, 7.2, 0.0)],
            },
            Beat {
                say: "Its table is too big for the fastest memory in a processor, and the trail jumps about all over it.",
                spoken: 5.75,
                pause: 0.73,
                text: "",
                after: 0.0,
                shots: &[shot(Wait, 7.2, 9.2, 6.4)],
            },
            Beat {
                say: "On our desktop, each jump took about sixty clock cycles to bring back an answer.",
                spoken: 4.52,
                pause: 0.72,
                text: "",
                after: 0.0,
                shots: &[shot(Wait, 9.2, 11.0, 0.0)],
            },
            Beat {
                say: "A processor can often hide a delay like that by starting the next piece of work early.",
                spoken: 4.30,
                pause: 0.74,
                text: "",
                after: 0.0,
                shots: &[shot(Wait, 11.0, 11.0, 0.0)],
            },
            Beat {
                say: "Here it can't, because the place to look next is part of the answer it's still waiting for.",
                spoken: 4.66,
                pause: 0.74,
                text: "Each step waits for the one before.",
                after: 0.0,
                shots: &[shot(Wait, 11.0, 11.0, 0.0)],
            },
            Beat {
                say: "So the way to speed this up is to have fewer steps that wait.",
                spoken: 3.34,
                pause: 2.00,
                text: "",
                after: 0.0,
                shots: &[shot(Wait, 11.0, 11.0, 0.0)],
            },
        ],
    },
    Part {
        name: "Together",
        chapter: "Rows that travel together",
        beats: &[
            Beat {
                say: "Look again at the six N's.",
                spoken: 1.72,
                pause: 0.49,
                text: "",
                after: 0.0,
                shots: &[shot(Ribbons, 0.0, 0.0, 0.0)],
            },
            Beat {
                say: "They start side by side at the top, and they land side by side below.",
                spoken: 4.66,
                pause: 0.80,
                text: "",
                after: 0.0,
                shots: &[shot(Ribbons, 0.0, 5.2, 0.0)],
            },
            Beat {
                say: "That's no accident: equal letters keep their order, so a run of the same letter always travels together.",
                spoken: 5.96,
                pause: 0.75,
                text: "",
                after: 0.0,
                shots: &[shot(Ribbons, 5.2, 5.3, 0.0)],
            },
            Beat {
                say: "Instead of six lines, we can draw one ribbon, and one ribbon would do just as well for six thousand rows.",
                spoken: 6.68,
                pause: 1.43,
                text: "",
                after: 0.0,
                shots: &[shot(Ribbons, 5.3, 9.0, 0.0)],
            },
            Beat {
                say: "This only saves work where the runs are long.",
                spoken: 2.40,
                pause: 0.38,
                text: "",
                after: 0.0,
                shots: &[shot(Ribbons, 9.0, 9.0, 0.0)],
            },
            Beat {
                say: "So the long runs become ribbons, and the rows in short runs are kept as they are, together with row fourteen, where the text starts.",
                spoken: 8.55,
                pause: 0.91,
                text: "",
                after: 0.0,
                shots: &[shot(Ribbons, 9.0, 12.7, 0.0)],
            },
            Beat {
                say: "Those are the rows in gold, and there are six of them.",
                spoken: 2.95,
                pause: 1.54,
                text: "Long runs become ribbons. Rows of short runs are [kept].",
                after: 0.0,
                shots: &[shot(Ribbons, 12.7, 13.8, 0.0)],
            },
            Beat {
                say: "Here is a real block, from a large file of Wikidata.",
                spoken: 3.62,
                pause: 0.73,
                text: "",
                after: 0.0,
                shots: &[shot(Ribbons, 14.0, 16.2, 0.0)],
            },
            Beat {
                say: "Only about seven runs in a hundred are long, yet they hold ninety per cent of the rows.",
                spoken: 5.26,
                pause: 0.78,
                text: "",
                after: 0.0,
                shots: &[shot(Ribbons, 16.2, 20.4, 0.0)],
            },
            Beat {
                say: "So the question is whether we can follow a whole ribbon at once.",
                spoken: 3.19,
                pause: 2.40,
                text: "In a real block, 6.7% of the runs hold 90% of the rows.",
                after: 0.0,
                shots: &[shot(Ribbons, 20.4, 20.4, 0.0)],
            },
        ],
    },
    Part {
        name: "FirstReturn",
        chapter: "First return",
        beats: &[
            Beat {
                say: "Suppose for a moment that we could already read the text.",
                spoken: 3.48,
                pause: 0.77,
                text: "",
                after: 0.0,
                shots: &[shot(Return, 0.0, 0.6, 0.0)],
            },
            Beat {
                say: "Start at a gold row, and read until you next arrive at a gold row.",
                spoken: 4.50,
                pause: 1.69,
                text: "",
                after: 0.0,
                shots: &[shot(Return, 0.6, 4.2, 0.0)],
            },
            Beat {
                say: "That's called a first return, and the letters you pass on the way are its return word.",
                spoken: 5.45,
                pause: 0.73,
                text: "A _return word_: from one kept row to the next.",
                after: 0.0,
                shots: &[shot(Return, 4.2, 5.2, 0.0)],
            },
            Beat {
                say: "Each of the six gold rows has one, and between them they spell out the entire text.",
                spoken: 5.10,
                pause: 0.72,
                text: "",
                after: 0.0,
                shots: &[shot(Return, 9.2, 12.9, 0.0)],
            },
            Beat {
                say: "With those six words, we could cross it in six hops.",
                spoken: 3.60,
                pause: 0.73,
                text: "",
                after: 0.0,
                shots: &[shot(Return, 12.9, 12.9, 0.0)],
            },
            Beat {
                say: "The trouble is that the decoder doesn't have the text, because that's the very thing it's trying to find.",
                spoken: 5.48,
                pause: 0.92,
                text: "",
                after: 0.0,
                shots: &[shot(Return, 5.5, 8.9, 0.0)],
            },
            Beat {
                say: "So it has to build the words from the ribbons alone, and we'll clear a space for them on the left.",
                spoken: 4.74,
                pause: 2.30,
                text: "",
                after: 0.0,
                shots: &[shot(Return, 13.0, 17.0, 0.0)],
            },
        ],
    },
    Part {
        name: "Joining",
        chapter: "The joins",
        beats: &[
            Beat {
                say: "We begin with the last six rows.",
                spoken: 2.67,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Joins, 0.0, 2.8, 0.0)],
            },
            Beat {
                say: "They end in A and start with N, so in the text, each of these A's is followed by an N.",
                spoken: 7.61,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Joins, 2.8, 5.1, 0.0)],
            },
            Beat {
                say: "The ribbon shows us where those N's are, so we can pick up all six A's at once, and set them down on top.",
                spoken: 8.67,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Joins, 5.1, 8.0, 0.0)],
            },
            Beat {
                say: "That was one join, and it has saved a step in six different places in the text.",
                spoken: 6.20,
                pause: 0.75,
                text: "One join. Six places in the text.",
                after: 0.0,
                shots: &[shot(Joins, 8.0, 12.3, 0.0)],
            },
            Beat {
                say: "The next three rows end in a space and start with B, so the spaces go on top of the B's.",
                spoken: 7.61,
                pause: 0.75,
                text: "",
                after: 0.0,
                shots: &[shot(Joins, 12.3, 17.2, 0.0)],
            },
            Beat {
                say: "The third join is a little different, because three rows meet a ribbon that is six wide.",
                spoken: 6.20,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Joins, 17.2, 21.6, 0.0)],
            },
            Beat {
                say: "So we cut the ribbon, and join the half that fits.",
                spoken: 4.08,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Joins, 21.6, 25.0, 0.0)],
            },
            Beat {
                say: "The text shows us why: the pair A N turns up six times, but only three of those come after a B.",
                spoken: 7.96,
                pause: 1.55,
                text: "",
                after: 0.0,
                shots: &[shot(Joins, 25.0, 31.3, 0.0)],
            },
            Beat {
                say: "Those are all the moves we need, and with every join, the stacks hold longer pieces of the text.",
                spoken: 6.91,
                pause: 2.50,
                text: "",
                after: 0.0,
                shots: &[shot(Joins, 31.3, 48.6, 0.0)],
            },
            Beat {
                say: "This chart counts the rows that each join moved.",
                spoken: 3.38,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Joins, 48.6, 55.4, 0.0)],
            },
            Beat {
                say: "They all cost about the same, because a ribbon is a single entry however wide it is.",
                spoken: 6.20,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Joins, 55.4, 59.6, 0.0)],
            },
            Beat {
                say: "In our real block, the largest join moved almost twelve thousand rows at once.",
                spoken: 5.14,
                pause: 0.75,
                text: "",
                after: 0.0,
                shots: &[shot(Joins, 59.6, 59.6, 0.0)],
            },
            Beat {
                say: "After fourteen joins, only the gold rows are left, each with its finished word.",
                spoken: 5.14,
                pause: 2.30,
                text: "14 joins make this map: six hops, not 33.",
                after: 0.0,
                shots: &[shot(Joins, 59.6, 65.5, 0.0)],
            },
        ],
    },
    Part {
        name: "Hops",
        chapter: "Six hops",
        beats: &[
            Beat {
                say: "Are they the right words?",
                spoken: 1.96,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Expand, 0.0, 1.0, 0.0)],
            },
            Beat {
                say: "If we unroll one along the text, it matches the nine letters that the original walk wrote one by one, and the other words fill in the rest.",
                spoken: 10.08,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Expand, 1.0, 16.0, 0.0)],
            },
            Beat {
                say: "This method is called first-return induction, and a model of it has been proved correct in Lean, a proof checker.",
                spoken: 7.26,
                pause: 0.75,
                text: "This method is called _first-return induction_.",
                after: 0.0,
                shots: &[shot(Expand, 16.1, 18.6, 0.0)],
            },
            Beat {
                say: "Now we can take the walk again, by the same rules as before, only this time there are just six lines, and each one carries a whole word.",
                spoken: 10.08,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Tour, 0.0, 4.6, 0.0)],
            },
            Beat {
                say: "Six hops, and the text is complete.",
                spoken: 2.67,
                pause: 2.25,
                text: "",
                after: 0.0,
                shots: &[shot(Tour, 4.6, 10.4, 0.0)],
            },
            Beat {
                say: "In the real block, about eleven thousand joins turn nine hundred thousand steps into ninety thousand hops.",
                spoken: 6.20,
                pause: 0.50,
                text: "Here 11,215 joins turn 899,931 steps into 89,874 hops.",
                after: 0.0,
                shots: &[shot(Tape, 10.9, 15.0, 0.0)],
            },
            Beat {
                say: "Those still have to wait for memory, so mibz2 sends out twelve walkers from different places in the text, and while one is waiting, the others move on.",
                spoken: 10.08,
                pause: 2.30,
                text: "",
                after: 0.0,
                shots: &[shot(Tour, 14.2, 20.0, 0.0)],
            },
        ],
    },
    Part {
        name: "Save",
        chapter: "What does it save?",
        beats: &[
            Beat {
                say: "So does ten times fewer steps make it ten times faster?",
                spoken: 4.08,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Work, 17.1, 19.5, 0.0)],
            },
            Beat {
                say: "No, because the map of words has to be built first, and on one thread that takes slightly longer than following it and writing out the text.",
                spoken: 9.73,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Work, 19.5, 22.4, 0.0)],
            },
            Beat {
                say: "The rest of the job, unpacking and checking, takes as long as it ever did.",
                spoken: 5.49,
                pause: 0.75,
                text: "",
                after: 0.0,
                shots: &[shot(Work, 22.4, 28.4, 0.0)],
            },
            Beat {
                say: "It also depends on what's in the file.",
                spoken: 3.02,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Tape, 19.0, 21.5, 0.0)],
            },
            Beat {
                say: "Wikidata has long runs, so there the map earns its keep.",
                spoken: 4.08,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Tape, 21.5, 21.5, 0.0)],
            },
            Beat {
                say: "Ordinary prose has short ones, so mibz2 visits every row after all, but in thirty-two places at once, so that the waits overlap.",
                spoken: 8.32,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Tape, 21.5, 21.5, 0.0)],
            },
            Beat {
                say: "It decides that for you, block by block.",
                spoken: 3.02,
                pause: 1.80,
                text: "",
                after: 0.0,
                shots: &[shot(Tape, 21.5, 21.5, 0.0)],
            },
        ],
    },
    Part {
        name: "Calls",
        chapter: "Which call should you use?",
        beats: &[
            Beat {
                say: "What you do choose is how to hand over the file.",
                spoken: 2.55,
                pause: 0.73,
                text: "",
                after: 0.0,
                shots: &[shot(Lanes, 0.0, 2.2, 0.0)],
            },
            Beat {
                say: "A large file has many blocks, and each can be decoded separately, so there's work for every core.",
                spoken: 6.02,
                pause: 0.72,
                text: "",
                after: 0.0,
                shots: &[shot(Lanes, 2.2, 4.6, 0.0)],
            },
            Beat {
                say: "If your data arrives as a stream, use the parallel reader.",
                spoken: 3.58,
                pause: 0.73,
                text: "",
                after: 0.0,
                shots: &[shot(Lanes, 4.7, 5.9, 0.0)],
            },
            Beat {
                say: "You can't tell where one block ends without reading its codes, so a single thread reads ahead, and passes the blocks to the others.",
                spoken: 7.30,
                pause: 0.74,
                text: "",
                after: 0.0,
                shots: &[shot(Lanes, 5.9, 8.9, 0.0)],
            },
            Beat {
                say: "Adding threads helps until they catch up with that one.",
                spoken: 2.63,
                pause: 0.73,
                text: "",
                after: 0.0,
                shots: &[shot(Lanes, 8.9, 11.2, 0.0)],
            },
            Beat {
                say: "On our ten-core desktop, that happened at about eight threads, and just under six gigabytes a second.",
                spoken: 5.74,
                pause: 0.73,
                text: "",
                after: 0.0,
                shots: &[shot(Lanes, 11.2, 13.6, 0.0)],
            },
            Beat {
                say: "If you have the whole file in memory, use the in-memory reader.",
                spoken: 3.40,
                pause: 0.61,
                text: "",
                after: 0.0,
                shots: &[shot(Lanes, 16.0, 16.5, 0.0)],
            },
            Beat {
                say: "Every block starts with a recognisable mark, so all the threads can search for those marks together.",
                spoken: 5.28,
                pause: 0.82,
                text: "",
                after: 0.0,
                shots: &[shot(Lanes, 16.5, 18.15, 0.0)],
            },
            Beat {
                say: "With ten threads, that reached nearly eight gigabytes a second.",
                spoken: 3.42,
                pause: 0.73,
                text: "",
                after: 0.0,
                shots: &[shot(Lanes, 18.15, 21.8, 0.0)],
            },
            Beat {
                say: "Both of those hand you the output piece by piece.",
                spoken: 2.52,
                pause: 0.68,
                text: "",
                after: 0.0,
                shots: &[shot(Lanes, 25.8, 26.8, 0.0)],
            },
            Beat {
                say: "If you need it all in one piece, use decode parallel.",
                spoken: 3.24,
                pause: 0.72,
                text: "",
                after: 0.0,
                shots: &[shot(Lanes, 26.8, 27.6, 0.0)],
            },
            Beat {
                say: "Nothing comes back until everything is done, and it needs new memory for the entire output, so it ran at about six gigabytes a second.",
                spoken: 8.21,
                pause: 0.74,
                text: "",
                after: 0.0,
                shots: &[shot(Lanes, 27.6, 30.7, 0.0)],
            },
            Beat {
                say: "Those speeds are for Wikidata, which packs down eighteen to one.",
                spoken: 3.67,
                pause: 0.17,
                text: "",
                after: 0.0,
                shots: &[shot(Lanes, 21.8, 21.8, 0.0)],
            },
            Beat {
                say: "Prose is several times slower, so do measure with your own files.",
                spoken: 4.37,
                pause: 0.85,
                text: "",
                after: 0.0,
                shots: &[shot(Guide, 0.0, 4.4, 0.0)],
            },
            Beat {
                say: "This table brings it all together.",
                spoken: 1.52,
                pause: 2.80,
                text: "",
                after: 0.0,
                shots: &[shot(Guide, 4.4, 8.6, 0.0)],
            },
        ],
    },
    Part {
        name: "Less",
        chapter: "Less to wait for",
        beats: &[
            Beat {
                say: "So bzip2 shuffles a text to make it small, and the usual way back takes a step for every byte, each one waiting for the last.",
                spoken: 9.38,
                pause: 0.50,
                text: "",
                after: 0.0,
                shots: &[shot(Close, 0.0, 2.85, 0.0)],
            },
            Beat {
                say: "mibz2 first joins up the rows that travel together, and where the runs are long, that leaves far fewer steps to wait for.",
                spoken: 8.32,
                pause: 2.80,
                text: "Join what travels together, and wait for less.",
                after: 0.0,
                shots: &[shot(Close, 2.85, 2.85, 0.0)],
            },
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

fn placed(beats: &[Beat]) -> Vec<Placed> {
    let mut all = Vec::new();
    let mut start = 0.0;
    for (i, b) in beats.iter().enumerate() {
        let room = b.seconds() + if i == 0 { LEAD } else { 0.0 };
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
    /// The last picture of the chapter before.
    before: Option<Shot>,
    last: bool,
    acts: Arc<Vec<Box<dyn Picture>>>,
}

pub fn chapters(acts: &Arc<Vec<Box<dyn Picture>>>) -> Vec<Chapter> {
    let mut before = None;
    let end = PARTS.len() - 1;
    PARTS
        .iter()
        .enumerate()
        .map(|(k, part)| {
            let shots = placed(part.beats);
            let mut start = LEAD;
            let cues = part
                .beats
                .iter()
                .map(|b| {
                    let from = start;
                    start += b.seconds();
                    Cue { from: from + b.after, to: start, text: b.text, say: b.say, spoken: (from, from + b.spoken) }
                })
                .collect();
            let old = before.replace(shots.last().expect("a shot").shot);
            Chapter { part, shots, cues, before: old, last: k == end, acts: Arc::clone(acts) }
        })
        .collect()
}

impl Chapter {
    pub fn seconds(&self) -> f32 {
        LEAD + self.part.beats.iter().map(Beat::seconds).sum::<f32>()
    }

    pub fn entry(&self) -> Entry {
        Entry { name: self.part.name, chapter: Some(self.part.chapter), start: 0.0, seconds: self.seconds(), cues: self.cues.clone() }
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
        let before = if k == 0 { self.before } else { Some(self.shots[k - 1].shot) };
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
        // The opening has the film's own title
        let name = self.before.is_some().then(|| heading(t, self.part.chapter));
        fframes::svgr!(<g>{self.picture(t)}{name}{captions(&self.cues, t, self.last)}</g>)
    }

    fn name(&self) -> &'static str {
        self.part.name
    }
}
