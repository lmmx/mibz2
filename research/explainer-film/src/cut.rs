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
/// From the start of a beat to its first word.
pub const LEAD: f32 = 0.3;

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
        LEAD + self.spoken + self.pause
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
                say: "bzip2 makes files small by scrambling them first.",
                spoken: 4.3,
                pause: 0.6,
                text: "",
                after: 0.0,
                shots: &[shot(Opening, 0.0, 0.6, 0.0)],
            },
            Beat {
                say: "To get your text back, a decoder has to unscramble it, and the usual way is one letter at a time, each step waiting for the last.",
                spoken: 12.1,
                pause: 2.5,
                text: "",
                after: 0.0,
                shots: &[shot(Opening, 0.6, 0.6, 3.5), shot(Opening, 0.6, 4.4, 0.0)],
            },
            Beat {
                say: "mibz2 does most of that work in groups, so far fewer steps are left to wait for.",
                spoken: 8.7,
                pause: 2.5,
                text: "",
                after: 0.0,
                shots: &[shot(Opening, 4.4, 7.3, 0.0)],
            },
            Beat {
                say: "We'll see how that works, and then what it means for your program: what speed to expect, and which call to use.",
                spoken: 10.0,
                pause: 1.5,
                text: "",
                after: 0.0,
                shots: &[shot(Opening, 7.3, 7.3, 0.0), shot(Opening, 7.3, 9.0, 1.7)],
            },
        ],
    },
    Part {
        name: "Sort",
        chapter: "Why scramble a text?",
        beats: &[
            Beat {
                say: "Here is our text. The long repeat at the end is shortened first, to four letters and a count.",
                spoken: 8.7,
                pause: 1.0,
                text: "",
                after: 0.0,
                shots: &[shot(Arrange, 0.0, 4.9, 0.0)],
            },
            Beat {
                say: "Now write the text out again and again, each time moving the first letter round to the end.",
                spoken: 8.2,
                pause: 1.0,
                text: "",
                after: 0.0,
                shots: &[shot(Arrange, 4.9, 8.85, 0.0)],
            },
            Beat {
                say: "Then sort the rows, like words in a dictionary.",
                spoken: 4.3,
                pause: 2.5,
                text: "",
                after: 0.0,
                shots: &[shot(Arrange, 8.85, 12.0, 0.0)],
            },
            Beat {
                say: "Look at the rows that begin with n. In this text, an n always follows an a. And because each row wraps around, that a is at the far end.",
                spoken: 13.4,
                pause: 2.5,
                text: "",
                after: 0.0,
                shots: &[shot(Arrange, 12.0, 16.9, 0.0)],
            },
            Beat {
                say: "So the sort has gathered six a's in the last column. bzip2 keeps only that column, and the number of the row we started from.",
                spoken: 11.7,
                pause: 2.0,
                text: "Store only the last column, and the number 14.",
                after: 0.0,
                shots: &[shot(Arrange, 16.9, 21.5, 0.0)],
            },
            Beat {
                say: "This is cheap to store, because the same few letters keep coming back.",
                spoken: 6.1,
                pause: 1.5,
                text: "Runs of equal letters pack into 66 bits.",
                after: 0.0,
                shots: &[shot(Arrange, 21.5, 24.6, 0.0)],
            },
            Beat {
                say: "To read it back, bzip2 keeps a list of letters, with the most recent at the front.",
                spoken: 8.2,
                pause: 1.0,
                text: "",
                after: 0.0,
                shots: &[shot(Unpack, 0.0, 5.2, 0.0)],
            },
            Beat {
                say: "Each code names a place in that list. The letter there is written, and moves to the front.",
                spoken: 8.2,
                pause: 2.5,
                text: "",
                after: 0.0,
                shots: &[shot(Unpack, 5.2, 10.4, 0.0)],
            },
            Beat {
                say: "That gives us the column again. It has all the right letters, in the wrong order.",
                spoken: 7.4,
                pause: 2.0,
                text: "",
                after: 0.0,
                shots: &[shot(Unpack, 10.4, 18.9, 4.5), shot(Unpack, 26.0, 29.0, 0.0)],
            },
        ],
    },
    Part {
        name: "Unscramble",
        chapter: "Why is unscrambling slow?",
        beats: &[
            Beat {
                say: "To put them in order, we need to know which letter follows which.",
                spoken: 6.1,
                pause: 0.6,
                text: "",
                after: 0.0,
                shots: &[shot(Walk, 0.0, 0.5, 0.0)],
            },
            Beat {
                say: "Sort the column, and we have the first letter of every row, as well as the last.",
                spoken: 7.8,
                pause: 1.5,
                text: "",
                after: 0.0,
                shots: &[shot(Walk, 0.5, 5.9, 0.0)],
            },
            Beat {
                say: "Equal letters keep their order, so we can link each letter at the top to the same letter below.",
                spoken: 8.7,
                pause: 1.5,
                text: "Equal letters keep their order.",
                after: 0.0,
                shots: &[shot(Walk, 5.9, 5.9, 0.0)],
            },
            Beat {
                say: "Now start at row fourteen. Follow its line down, and write the letter.",
                spoken: 6.1,
                pause: 1.0,
                text: "",
                after: 0.0,
                shots: &[shot(Walk, 15.0, 20.3, 0.0)],
            },
            Beat {
                say: "Straight above is the letter that comes next. So go up, and follow that line down.",
                spoken: 7.4,
                pause: 3.0,
                text: "",
                after: 0.0,
                shots: &[shot(Walk, 20.3, 26.1, 0.0)],
            },
            Beat {
                say: "Keep going, and the text comes back.",
                spoken: 3.4,
                pause: 5.0,
                text: "33 steps write all 33 bytes, in order.",
                after: 4.8,
                shots: &[shot(Walk, 26.1, 31.1, 4.8), shot(Walk, 31.1, 34.9, 4.0)],
            },
            Beat {
                say: "But the number of the next row is stored in the row we are visiting.",
                spoken: 6.9,
                pause: 1.0,
                text: "",
                after: 0.0,
                shots: &[shot(Wait, 0.0, 6.3, 0.0)],
            },
            Beat {
                say: "Until that arrives from memory, we don't know where to go. So every step has to wait for the one before.",
                spoken: 9.5,
                pause: 1.5,
                text: "Each step waits for the one before.",
                after: 0.0,
                shots: &[shot(Wait, 6.3, 11.0, 0.0)],
            },
            Beat {
                say: "A real block can have nine hundred thousand rows. That is a lot of waiting.",
                spoken: 6.9,
                pause: 2.0,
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
                say: "Must we really take every step? Look again at the six n's. They start side by side, and they land side by side.",
                spoken: 10.4,
                pause: 1.5,
                text: "",
                after: 0.0,
                shots: &[shot(Ribbons, 0.0, 0.0, 3.5), shot(Ribbons, 0.0, 5.2, 0.0)],
            },
            Beat {
                say: "So we can treat them as one ribbon.",
                spoken: 3.9,
                pause: 2.5,
                text: "",
                after: 0.0,
                shots: &[shot(Ribbons, 5.2, 9.0, 0.0)],
            },
            Beat {
                say: "Joining a ribbon to the next one costs the same, whether it is six rows wide or six thousand. Everything that follows depends on that.",
                spoken: 11.3,
                pause: 2.0,
                text: "One join, whatever the width.",
                after: 0.0,
                shots: &[shot(Ribbons, 9.0, 9.0, 0.0)],
            },
            Beat {
                say: "It only pays when the ribbon is wide. So where a run of letters is short, we leave its rows alone.",
                spoken: 9.5,
                pause: 1.0,
                text: "",
                after: 0.0,
                shots: &[shot(Ribbons, 9.0, 11.15, 0.0)],
            },
            Beat {
                say: "Those are the gold ones, along with the row where the text starts.",
                spoken: 6.1,
                pause: 2.0,
                text: "Long runs become ribbons. Rows of short runs are [kept].",
                after: 0.0,
                shots: &[shot(Ribbons, 11.15, 13.8, 0.0)],
            },
            Beat {
                say: "In this real block, a few wide ribbons hold nine tenths of the rows.",
                spoken: 6.5,
                pause: 3.0,
                text: "In a real block, 6.7% of the runs hold 90% of the rows.",
                after: 0.0,
                shots: &[shot(Ribbons, 14.0, 20.4, 0.0)],
            },
        ],
    },
    Part {
        name: "FirstReturn",
        chapter: "First return",
        beats: &[
            Beat {
                say: "Start at a gold row, and read until you first come back to a gold row.",
                spoken: 7.4,
                pause: 2.5,
                text: "",
                after: 0.0,
                shots: &[shot(Return, 0.0, 5.0, 0.0)],
            },
            Beat {
                say: "That stretch of text is called a return word.",
                spoken: 4.3,
                pause: 2.0,
                text: "A _return word_: from one kept row to the next.",
                after: 0.0,
                shots: &[shot(Return, 5.0, 5.0, 0.0)],
            },
            Beat {
                say: "Six gold rows give six words, and together they make the whole text.",
                spoken: 6.1,
                pause: 2.0,
                text: "",
                after: 0.0,
                shots: &[shot(Return, 9.2, 12.9, 0.0)],
            },
            Beat {
                say: "With those words, we could cross the text in six hops.",
                spoken: 5.2,
                pause: 1.0,
                text: "",
                after: 0.0,
                shots: &[shot(Return, 12.9, 12.9, 0.0)],
            },
            Beat {
                say: "But the decoder doesn't have the text yet, so it has to build the words from the ribbons.",
                spoken: 8.2,
                pause: 1.0,
                text: "",
                after: 0.0,
                shots: &[shot(Return, 5.5, 8.9, 0.0)],
            },
            Beat {
                say: "Each word gets a place of its own, on the left.",
                spoken: 5.2,
                pause: 2.0,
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
                say: "Take the last six rows. They end in a, and begin with n. So in the text, each of these a's is followed by an n.",
                spoken: 11.7,
                pause: 1.0,
                text: "",
                after: 0.0,
                shots: &[shot(Joins, 0.0, 5.1, 0.0)],
            },
            Beat {
                say: "That means we can pick up all six a's, and set them down on their n's.",
                spoken: 7.4,
                pause: 3.0,
                text: "",
                after: 0.0,
                shots: &[shot(Joins, 5.1, 8.0, 0.0)],
            },
            Beat {
                say: "One move, and six steps of the walk are gone.",
                spoken: 4.7,
                pause: 2.0,
                text: "One join. Six places in the text.",
                after: 0.0,
                shots: &[shot(Joins, 8.0, 12.3, 0.0)],
            },
            Beat {
                say: "The same again. Each of these spaces is followed by a b.",
                spoken: 5.6,
                pause: 2.5,
                text: "",
                after: 0.0,
                shots: &[shot(Joins, 12.3, 17.2, 0.0)],
            },
            Beat {
                say: "Now three rows meet a ribbon that is six wide.",
                spoken: 4.7,
                pause: 1.5,
                text: "",
                after: 0.0,
                shots: &[shot(Joins, 17.2, 21.6, 0.0)],
            },
            Beat {
                say: "Only half of it belongs to them, so we cut the ribbon, and join that half.",
                spoken: 7.4,
                pause: 2.0,
                text: "",
                after: 0.0,
                shots: &[shot(Joins, 21.6, 25.0, 0.0)],
            },
            Beat {
                say: "The text shows why. The letters a, n appear together six times: three times after a b, and three times after an n.",
                spoken: 10.4,
                pause: 2.0,
                text: "",
                after: 0.0,
                shots: &[shot(Joins, 25.0, 31.3, 0.0)],
            },
            Beat {
                say: "From here on, it's the same few moves. Watch the words grow.",
                spoken: 5.6,
                pause: 7.0,
                text: "",
                after: 0.0,
                shots: &[shot(Joins, 31.3, 36.1, 5.0), shot(Joins, 36.1, 48.6, 0.0)],
            },
            Beat {
                say: "The chart shows how many rows each join moved. Every join cost the same.",
                spoken: 6.5,
                pause: 2.5,
                text: "",
                after: 0.0,
                shots: &[shot(Joins, 48.6, 59.6, 0.0)],
            },
            Beat {
                say: "Fourteen joins, and only the gold rows are left, each with its word. This is our map of the text.",
                spoken: 9.1,
                pause: 2.0,
                text: "14 joins make this map: six hops, not 33.",
                after: 0.0,
                shots: &[shot(Joins, 59.6, 65.5, 0.0)],
            },
        ],
    },
    Part {
        name: "Gain",
        chapter: "What did we gain?",
        beats: &[
            Beat {
                say: "Lay one word back on the text, and it is exactly the stretch the old walk would have written.",
                spoken: 8.7,
                pause: 2.0,
                text: "",
                after: 0.0,
                shots: &[shot(Expand, 0.0, 11.0, 0.0)],
            },
            Beat {
                say: "The others fill in the rest.",
                spoken: 3.0,
                pause: 3.0,
                text: "",
                after: 0.0,
                shots: &[shot(Expand, 11.0, 16.0, 0.0)],
            },
            Beat {
                say: "This is called first-return induction.",
                spoken: 2.6,
                pause: 2.5,
                text: "This method is called _first-return induction_.",
                after: 0.0,
                shots: &[shot(Expand, 16.1, 18.6, 0.0)],
            },
            Beat {
                say: "Now we take the walk again, by the same rule. But this time, each line has a whole word on it.",
                spoken: 9.5,
                pause: 1.0,
                text: "",
                after: 0.0,
                shots: &[shot(Tour, 0.0, 4.6, 0.0)],
            },
            Beat {
                say: "Six hops, and the text is whole.",
                spoken: 3.4,
                pause: 4.0,
                text: "",
                after: 0.0,
                shots: &[shot(Tour, 4.6, 10.4, 0.0)],
            },
            Beat {
                say: "It took fourteen joins, and then six waits instead of thirty-three.",
                spoken: 5.2,
                pause: 2.5,
                text: "The same bytes, by another path:\n14 joins, then six waits instead of 33.",
                after: 0.0,
                shots: &[shot(Settle, 17.0, 23.3, 0.0)],
            },
            Beat {
                say: "On the real block, eleven thousand joins turn nine hundred thousand steps into about ninety thousand hops.",
                spoken: 7.8,
                pause: 2.5,
                text: "Here 11,215 joins turn 899,931 steps into 89,874 hops.",
                after: 0.0,
                shots: &[shot(Tape, 10.9, 15.0, 0.0)],
            },
            Beat {
                say: "That's a tenth of the steps, but it isn't ten times faster. Building the map takes time too, and the rest of the decoding is still there to do.",
                spoken: 13.0,
                pause: 2.5,
                text: "",
                after: 0.0,
                shots: &[shot(Work, 17.1, 28.4, 0.0)],
            },
            Beat {
                say: "So the data matters. Long runs, as in this Wikidata file, repay the cost.",
                spoken: 6.5,
                pause: 1.0,
                text: "",
                after: 0.0,
                shots: &[shot(Tape, 19.0, 21.5, 0.0)],
            },
            Beat {
                say: "Where runs are short, as in prose, mibz2 visits every row instead, in many places at once.",
                spoken: 8.7,
                pause: 2.0,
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
                say: "Now, your program. A large file has many blocks, so threads can share them. There are three ways to hand the file over.",
                spoken: 10.4,
                pause: 1.5,
                text: "",
                after: 0.0,
                shots: &[shot(Lanes, 0.0, 4.6, 0.0)],
            },
            Beat {
                say: "If your data arrives as a stream, use the parallel reader. One thread reads ahead, in order, and the others do the rest.",
                spoken: 10.4,
                pause: 1.5,
                text: "",
                after: 0.0,
                shots: &[shot(Lanes, 4.7, 10.3, 0.0)],
            },
            Beat {
                say: "More threads help until they catch up with that one. On a ten-core desktop, that was at about eight threads, and nearly six gigabytes a second.",
                spoken: 11.7,
                pause: 2.5,
                text: "",
                after: 0.0,
                shots: &[shot(Lanes, 10.3, 13.6, 0.0)],
            },
            Beat {
                say: "If the whole file is already in memory, use the in-memory reader. The threads can find the blocks for themselves.",
                spoken: 9.1,
                pause: 1.5,
                text: "",
                after: 0.0,
                shots: &[shot(Lanes, 16.0, 18.3, 0.0)],
            },
            Beat {
                say: "That kept all ten cores busy, and reached nearly eight gigabytes a second.",
                spoken: 6.1,
                pause: 2.5,
                text: "",
                after: 0.0,
                shots: &[shot(Lanes, 18.3, 21.8, 0.0)],
            },
            Beat {
                say: "Both hand you the output a piece at a time. If you need it all in one piece, use decode parallel.",
                spoken: 9.5,
                pause: 1.0,
                text: "",
                after: 0.0,
                shots: &[shot(Lanes, 26.2, 27.6, 0.0)],
            },
            Beat {
                say: "It needs memory for the entire result, and you wait until all of it is done. That ran at roughly six gigabytes a second.",
                spoken: 10.8,
                pause: 2.0,
                text: "",
                after: 0.0,
                shots: &[shot(Lanes, 27.6, 30.7, 0.0)],
            },
            Beat {
                say: "These speeds are for highly repetitive data. Prose is several times slower, so measure with your own.",
                spoken: 7.8,
                pause: 1.5,
                text: "",
                after: 0.0,
                shots: &[shot(Lanes, 21.8, 21.8, 0.0)],
            },
            Beat {
                say: "What you have tells you which one to use.",
                spoken: 4.3,
                pause: 8.0,
                text: "",
                after: 0.0,
                shots: &[shot(Guide, 0.0, 7.4, 0.0)],
            },
        ],
    },
    Part {
        name: "Less",
        chapter: "Less to wait for",
        beats: &[
            Beat {
                say: "bzip2 scrambles a text to make it small. The usual way back waits at every row.",
                spoken: 7.8,
                pause: 1.0,
                text: "",
                after: 0.0,
                shots: &[shot(Close, 0.0, 2.85, 0.0)],
            },
            Beat {
                say: "Join the rows that travel together, and there is much less left to wait for.",
                spoken: 6.9,
                pause: 3.0,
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
    for b in beats {
        let given: f32 = b.shots.iter().map(|s| s.seconds).sum();
        let rest = b.seconds() - given;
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
        start += b.seconds();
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
            let mut start = 0.0;
            let cues = part
                .beats
                .iter()
                .map(|b| {
                    let from = start;
                    start += b.seconds();
                    Cue { from: from + b.after, to: start, text: b.text, say: b.say, spoken: (from + LEAD, from + LEAD + b.spoken) }
                })
                .collect();
            let old = before.replace(shots.last().expect("a shot").shot);
            Chapter { part, shots, cues, before: old, last: k == end, acts: Arc::clone(acts) }
        })
        .collect()
}

impl Chapter {
    pub fn seconds(&self) -> f32 {
        self.part.beats.iter().map(Beat::seconds).sum()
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
