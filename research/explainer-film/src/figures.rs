//! Where every figure on screen comes from.
//!
//! The table is worked out from the recorded data, never from the scenes. `tests/figures.rs` reads the finished pictures
//! and compares: a line with a number in it that is not in the table fails, and so does an entry that never appears.
//! A sentence that states a number is held against the data here. `words figures` prints the table for the evidence ledger.

use crate::trace::Trace;
use std::collections::BTreeSet;

/// The release that is shown.
pub const RELEASE: &str = "0.5.36";
const BEFORE: &str = "0.5.35";

#[derive(Debug, Clone)]
pub enum Shown {
    /// A line as it stands on screen, captions included.
    Line(String),
    /// A counter: any number between the two, then the unit. `end` is where it stops.
    Count { from: usize, end: usize, one: &'static str, many: &'static str },
    /// Numbers that stand alone, such as those of rows.
    Numbers(Vec<usize>),
    /// A value that changes, and all it may be. The last is where it ends.
    Values { what: &'static str, all: Vec<String> },
}

#[derive(Debug, Clone)]
pub struct Figure {
    pub scene: &'static str,
    pub shown: Shown,
    pub source: &'static str,
}

impl Figure {
    pub fn allows(&self, line: &str) -> bool {
        match &self.shown {
            Shown::Line(l) => l == line,
            Shown::Count { from, end, one, many } => line.split_once(' ').is_some_and(|(number, unit)| {
                let all = *from.min(end)..=*from.max(end);
                number
                    .replace(',', "")
                    .parse()
                    .is_ok_and(|k| all.contains(&k) && grouped(k) == number && unit == if k == 1 { *one } else { *many })
            }),
            Shown::Numbers(all) => line.parse().is_ok_and(|k| all.contains(&k)),
            Shown::Values { all, .. } => all.iter().any(|v| v == line),
        }
    }

    /// What must have been on screen at some time.
    pub fn needs(&self) -> Option<String> {
        match &self.shown {
            Shown::Line(l) => Some(l.clone()),
            Shown::Count { end, one, many, .. } => Some(format!("{} {}", grouped(*end), if *end == 1 { one } else { many })),
            Shown::Numbers(_) => None,
            Shown::Values { all, .. } => all.last().cloned(),
        }
    }
}

/// Does a line state a number, in digits or in words?
pub fn numeric(line: &str) -> bool {
    const WORDS: [&str; 14] =
        ["two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "half", "tenth", "twice"];
    // The names of the format and its programs are not numbers
    let line = line.replace("bzip2", "").replace("bz2", "");
    line.contains(|c: char| c.is_ascii_digit())
        || line.split(|c: char| !c.is_alphabetic()).any(|w| WORDS.contains(&w.to_lowercase().as_str()))
}

/// 899931 as 899,931.
pub fn grouped(n: usize) -> String {
    let digits = n.to_string();
    let parts: Vec<&str> = digits.as_bytes().rchunks(3).rev().map(|c| std::str::from_utf8(c).expect("digits")).collect();
    parts.join(",")
}

/// The table as Markdown, a row for each figure.
pub fn table(t: &Trace) -> String {
    let mut out = String::from(
        "# Every figure on screen, and its source\n\n\
         Written by `cargo run --release --bin words figures`, which works each one out from the recorded data. A test reads the\n\
         pictures of the whole film and fails if a number on screen is not in this table, or one of these is never shown.\n\n\
         `mini`, `loop`, `block` and `bench` are the files in `fixtures/`. A path to a source file is one of mibz2's own, at the\n\
         release that is shown.\n\n\
         | scene | on screen | source |\n|---|---|---|\n",
    );
    for f in figures(t) {
        let shown = match &f.shown {
            Shown::Line(l) => l.clone(),
            Shown::Count { from, end, many, .. } => format!("{} to {} {many}, counted", grouped(*from), grouped(*end)),
            Shown::Numbers(all) if all.windows(2).all(|w| w[1] == w[0] + 1) && all.len() > 1 => {
                format!("{} to {}, as labels", all[0], all[all.len() - 1])
            }
            Shown::Numbers(all) => all.iter().map(|&n| grouped(n)).collect::<Vec<_>>().join(", "),
            Shown::Values { what, all } => format!("{what}, up to {}", all[all.len() - 1]),
        };
        let cell = |text: &str| text.replace('|', "\\|").replace('<', "&lt;");
        out.push_str(&format!("| {} | {} | {} |\n", f.scene, cell(&shown), cell(f.source)));
    }
    out
}

/// bzip2's checksum of some letters, one bit of the text at a time.
fn checksum(letters: &[u8]) -> String {
    let bits = letters.iter().flat_map(|&b| (0..8).rev().map(move |k| u32::from(b >> k & 1)));
    let sum = bits.fold(u32::MAX, |sum, bit| (sum << 1) ^ if sum >> 31 == bit { 0 } else { 0x04C1_1DB7 });
    format!("{:08x}", !sum)
}

fn word(n: usize) -> &'static str {
    ["none", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"][n]
}

fn capital(n: usize) -> String {
    let w = word(n);
    w[..1].to_uppercase() + &w[1..]
}

/// A version as the film writes it, without the letter of its tag.
fn bare(version: &str) -> &str {
    version.trim_start_matches('v')
}

fn percent(part: usize, whole: usize) -> f64 {
    100.0 * part as f64 / whole as f64
}

/// The table as it is built, a scene at a time.
struct Rows {
    scene: &'static str,
    all: Vec<Figure>,
}

impl Rows {
    fn add(&mut self, shown: Shown, source: &'static str) {
        self.all.push(Figure { scene: self.scene, shown, source });
    }

    /// A line written from the data.
    fn line(&mut self, text: impl Into<String>, source: &'static str) {
        self.add(Shown::Line(text.into()), source);
    }

    /// A sentence as it stands, and whether the data say the same.
    fn fact(&mut self, text: &str, source: &'static str, holds: bool) {
        assert!(holds, "{}: not so: {text}", self.scene);
        self.line(text, source);
    }

    fn count(&mut self, from: usize, end: usize, one: &'static str, many: &'static str, source: &'static str) {
        self.add(Shown::Count { from, end, one, many }, source);
    }
}

/// Rows of the miniature are numbered in these.
const NUMBERED: [&str; 16] = [
    "Arrange", "Square", "Unpack", "Walk", "Wait", "Bundle", "Groups", "Shorter", "Return", "Words", "Joins", "Expand", "Loop", "Tape",
    "Tour", "Settle",
];
/// And these say which text it is, and what counts as long in it.
const TAGGED: [&str; 8] = ["Shorter", "Return", "Words", "Joins", "Expand", "Loop", "Tape", "Tour"];

pub fn figures(t: &Trace) -> Vec<Figure> {
    let (mini, cycle, block, bench) = (&t.mini, &t.cycle, &t.block, &t.bench);
    let mut f = Rows { scene: "", all: Vec::new() };

    let (n, m, joins) = (mini.n, mini.open.m, mini.open.steps.len());
    let six = word(m);
    let text = mini.text.as_str();
    let (rows, kept, hops) = (grouped(block.n), block.open.m, block.open.hops);
    let small = format!("Our small text: {n} rows");
    let real = format!("A real block: {rows} rows");
    let real_long = format!("{real}. A ribbon takes {} or more", block.open.limit + 1);
    let machine = "i9-10900K";
    assert!(bench.machine.contains(machine));
    let megabytes = |bytes: usize| bytes as f64 / 1e6;
    let hop = "src/open/out_tail_tour.rs:495-520; src/open.rs:3015-3017";

    for scene in NUMBERED {
        f.scene = scene;
        f.line(format!("+{}", mini.rle1[0].count), "mini: rle1, the count byte");
        f.add(Shown::Numbers((0..n).collect()), "mini: rows, in order");
        let long = format!(". A ribbon takes {} or more", mini.open.limit + 1);
        if TAGGED.contains(&scene) {
            f.line(format!("{small}{long}"), "mini: n, open.limit");
        } else {
            f.line(small.clone(), "mini: n");
        }
        if scene == "Shorter" || scene == "Bundle" {
            // Told only in the course of the scene
            f.line(if scene == "Shorter" { small.clone() } else { format!("{small}{long}") }, "mini: n, open.limit");
        }
    }

    f.scene = "Opening";
    f.count(1, mini.walk.len(), "step", "steps", "mini: walk");
    f.count(1, mini.open.tour.len(), "hop", "hops", "mini: open.tour");
    f.line(format!("An ordinary decoder walks this text in {n} steps."), "mini: walk");
    f.line(format!("mibz2's method joins steps first, then makes {six} hops."), "mini: open.steps, open.tour");

    f.scene = "Arrange";
    let run = &mini.rle1[0];
    let copies = run.length - run.count as usize;
    f.line(format!("{} letters", text.len()), "mini: text");
    f.count(run.length, copies, "time", "times", "mini: rle1; the bracket lets go of the letters that become a count");
    f.line(format!("First, long repeats: {} equal letters, then a count.", word(copies)), "mini: rle1; bzip2 1.0.8, bzlib.c:215-247");
    f.line(format!("{n} bytes, with the count"), "mini: block");
    f.line(format!(", headers and tables: {} bytes", mini.stream.len() / 2), "mini: stream");
    f.line(format!("Store only the last column, and the number {}.", mini.primary), "mini: primary");
    f.line(format!("Runs of equal letters pack into {} bits.", mini.payload_bits), "mini: payload_bits");

    f.scene = "Front";
    f.line(format!("+{}", run.count), "mini: rle1, the count byte");
    f.add(Shown::Numbers((0..mini.alphabet.len()).collect()), "mini: alphabet, symbols: places in the list, and how many more");

    f.scene = "Square";
    let next = |row: usize| mini.walk[(mini.walk.iter().position(|&r| r == row).expect("a row") + 1) % n];
    let (second, third) = (next(mini.primary), next(next(mini.primary)));
    f.line(format!("row number {}", mini.primary), "mini: primary");
    f.line(format!("row number {second}"), "mini: walk");
    f.line(format!("row number {third}"), "mini: walk");
    let twelve = mini.last.iter().filter(|&&b| b == b'a').count();
    f.line(format!("{twelve} of them: which one is ours?"), "mini: last");
    f.scene = "Groups";
    f.line(format!("{twelve} together"), "mini: first");
    f.scene = "Words";
    let nine_steps = (1..n).find(|&k| mini.open.retained.contains(&mini.walk[k])).expect("a second kept row");
    f.line(format!("{nine_steps} characters"), "mini: walk, open.retained");
    f.line("1 character", "mini: open.links, the word of row 2");

    f.scene = "Unpack";
    for place in 1..mini.alphabet.len() {
        f.line(format!("place {place}"), "mini: codebooks, alphabet");
    }
    f.fact("one more", "mini: symbols", true);
    f.fact("two more", "mini: symbols", true);
    f.line("2×2", "a count's second digit, B: bzip2 1.0.8, decompress.c:385-402");
    f.line(real.clone(), "block: n");
    let tables = block.codebooks.len();
    f.line(format!("… {} in all, from {tables} tables", grouped(block.selectors)), "block: selectors, codebooks");
    let group = block.symbol_count.div_ceil(block.selectors);
    f.line(format!("Table for each {group} codes"), "block: symbol_count, selectors");
    f.line(format!("In a real block, the code table can change every {group} codes."), "block: symbol_count, selectors");

    f.scene = "Walk";
    f.add(Shown::Numbers((1..=n).collect()), "mini: walk, the steps taken");
    f.line(format!("Start at row {}. Follow the line down, and write the letter.", mini.primary), "mini: primary");
    f.line(format!("{n} steps write all {n} bytes, in order."), "mini: walk, block");

    f.scene = "Wait";
    let entry = "bzip2 1.0.8, decompress.c:565-572; lbzip2 2.5, decode.c:924";
    f.line("next row, 24 bits", entry);
    f.line("letter, 8 bits", entry);
    f.line(real.clone(), "block: n");
    f.line(format!("the table: {:.1} MB", megabytes(4 * block.n)), "block: n, at four bytes a row");
    f.line(format!("one wait: about {:.0} cycles", bench.load.cycles), "bench: load.cycles");
    let probe = format!("a memory probe, random reads over {} MiB, {machine}", bench.load.bytes >> 20);
    f.line(format!("Rows: this block's own walk. Cycles: {probe}"), "block: walk_first; bench: load.bytes, machine");
    for k in 1..=5 {
        f.line(format!("block {k}"), "a name, not a measurement");
    }
    f.count(0, n, "visit", "visits", "mini: walk");

    f.scene = "Shorter";
    let strip = |row: usize| mini.open.strips.iter().find(|s| (s.row..s.row + s.width).contains(&row));
    let passed = mini.walk[1];
    f.line(format!("{} together", strip(passed).expect("a ribbon into row 5").width), "mini: open.strips");
    let kept_two = mini.walk[(1..n).find(|&k| mini.open.retained.contains(&mini.walk[k])).expect("a second kept row")];
    let run_two = mini.last.iter().skip(kept_two - 1).take_while(|&&b| b == mini.last[kept_two]).count();
    f.fact("only 2", "mini: last", run_two == 2 && strip(kept_two).is_none());

    f.scene = "Large";
    f.line(real.clone(), "block: n");
    f.line(real_long.clone(), "block: n, open.limit");
    f.line(format!("{rows} rows"), "block: n");
    f.line(format!("{rows} steps"), "block: n");
    f.line(format!("{} hops", grouped(hops)), "block: open.hops");
    f.line(format!("{} joins", grouped(block.open.steps)), "block: open.steps");
    f.line(format!("the widest one passes over {} rows at once", grouped(block.open.removed_max)), "block: open.removed_max");
    let one_in_ten = (0.095..0.105).contains(&(kept as f64 / block.n as f64));
    f.fact("one row in ten keeps its own entry", "block: open.m / n", one_in_ten);
    f.fact("nine rows in ten belong to ribbons", "block: open.m / n", one_in_ten);
    f.line(format!("{} or more", mini.open.limit + 1), "mini: open.limit");
    f.line(format!("{} or more", block.open.limit + 1), "block: open.limit");
    let longest = mini.open.strips.iter().map(|s| s.width).max().expect("a run");
    let none = format!("The longest run in our small text is {longest}, so it would have none.");
    f.fact(&none, "mini: open.strips; block: open.limit", longest <= block.open.limit);

    f.scene = "Gain";
    let first = &bench.first;
    for (threads, ratio) in first.threads.iter().zip(&first.ratio) {
        f.line(threads.to_string(), "bench: first.threads");
        f.line(format!("{:.0}%", 100.0 * (ratio - 1.0)), "bench: first.ratio");
    }
    let against = format!("mibz2 {} against {}, {machine}. Whole decode, ten paired rounds", bare(&first.version), bare(&first.before));
    f.line(against, "bench: first");

    f.scene = "Return";
    f.line(format!("mibz2 finds all {six} words without this walk."), "mini: open.links");
    f.line(format!("{} places open, one for each kept row.", capital(m)), "mini: open.m");

    f.scene = "Joins";
    let step = |k: usize| &mini.open.steps[k - 1];
    let followed = |by: &str| text.matches(by).count();
    f.count(0, joins, "join", "joins", "mini: open.steps");
    f.count(n, m, "step left", "steps left", "mini: n, less the rows of each of open.steps");
    f.line(format!("{n} bytes, none lost"), "mini: block; tests/film.rs, replay");
    f.fact("Six times, a is followed by n.", "mini: text; open.steps[0]", followed("an") == 6 && step(1).rows == 6);
    f.fact("One join. Six places in the text.", "mini: open.steps[0].rows", step(1).rows == 6);
    let split = step(3);
    f.line(format!("{} paths", step(1).rows), "mini: open.steps[0].rows");
    f.line(format!("{} paths", split.rows), "mini: open.steps[2].rows");
    f.line(format!("{} rows", split.rows), "mini: open.steps[2].rows");
    f.line(format!("a ribbon of {}", split.out_width), "mini: open.steps[2].out_width");
    f.line(format!("{} rows meet a ribbon of {}.", capital(split.rows), word(split.out_width)), "mini: open.steps[2]");
    let halves = followed("ban") == 3 && followed("nan") == 3;
    f.fact("Three of the six an follow a b, and three follow an n.", "mini: text", halves);
    let commas = followed("banana,") == 2 && followed("banana!") == 1 && (step(7).into_width, step(7).rows) == (3, 2);
    f.fact("Two bananas are followed by a comma, one by an exclamation mark.", "mini: text; open.steps[6]", commas);
    f.line(format!("{joins} joins make this map: {six} hops, not {n}."), "mini: open.steps, n, open.m");

    f.fact("One join gives six shortcuts.", "mini: open.steps[0].rows", step(1).rows == 6);
    f.fact("One join: in six places, two steps have become one.", "mini: open.steps[0].rows", step(1).rows == 6);
    f.scene = "Expand";
    // The kept row's own letter comes after its ribbon's word
    let nine = mini.open.final_leaves.iter().any(|&id| mini.open.final_word[id].len() + 1 == 9);
    f.fact("Nine steps, one word, no kept row between.", "mini: open.final_leaves, final_word", nine);

    f.scene = "Loop";
    let another = format!("Another miniature: {} rows. A ribbon takes {} or more", cycle.n, cycle.open.limit + 1);
    f.line(another, "loop: n, open.limit");
    let last = cycle.open.steps.last().expect("a join");
    let ends = format!("rows {} and {}", last.first_row, last.first_row as usize + last.rows - 1);
    f.line(format!("lands on {ends}"), "loop: open.steps, the last");
    f.line(format!("leaves {ends}"), "loop: open.steps, the last");

    f.scene = "Tape";
    let copied: Vec<usize> = mini.open.steps.iter().filter_map(|s| s.tape).map(|(at, _)| at).collect();
    f.line(format!("0 to {}: single letters", copied[0] - 1), "mini: open.tape");
    f.add(Shown::Numbers(copied), "mini: open.steps[].tape, where each copy starts");
    f.fact(
        "Joining two words copies both to the end of a tape.",
        "mini: open.steps[].tape",
        mini.open.steps.iter().all(|s| s.tape.is_some() != (s.into_word.is_empty() || s.out_word.is_empty())),
    );
    f.fact("one copy, for six rows", "mini: open.steps[].tape, rows", mini.open.steps.iter().any(|s| s.tape.is_some() && s.rows == 6));
    let turned = format!("Here {} joins turn {rows} steps into {} hops.", grouped(block.open.steps), grouped(hops));
    f.line(turned, "block: open.steps, n, open.hops");
    f.line(real_long.clone(), "block: n, open.limit");
    let turn = format!("{} joins turn {rows} steps into {} hops.", grouped(block.open.steps), grouped(hops));
    f.line(turn, "block: open.steps, n, open.hops");
    f.fact("length 0", "mini: open.bands, the words of one letter", mini.open.bands.iter().any(|b| b.word.len() == 1));
    for band in mini.open.bands.iter().filter(|b| b.word.len() > 1) {
        let made = mini.open.steps.iter().rev().filter(|s| s.joined == band.word[..band.word.len() - 1]).find_map(|s| s.tape);
        f.line(format!("{},", made.expect("a join that made it").0), "mini: open.bands; open.steps[].tape of the join that made it");
    }
    f.count(0, block.open.steps, "join", "joins", "block: open.steps, counted as they go");
    f.count(block.n, hops, "step left", "steps left", "block: n, less the rows of every join so far");
    let runs = &block.runs;
    f.line(format!("{} runs, {} of them long", grouped(runs.all), grouped(runs.thick)), "block: runs.all, runs.thick");
    f.line(format!("{rows} rows"), "block: n");
    f.line(format!("the largest takes {} rows at once", grouped(block.open.removed_max)), "block: open.removed_max");
    f.line(format!("this block: {:.1} runs for every 100 rows", percent(block.runs.records, block.n)), "block: runs.records / n");
    f.line("1.6", "src/open.rs:2287, one in 64; 10 and 21 are OPEN_OUTRIGHT and OPEN_BAND, src/open.rs:2213-2214");
    f.line("in 32 places at once", "src/bwt.rs:864, FLAGGED_LANES");
    let equal = mini.runs.len();
    f.line(format!("our small text: {:.1}", percent(equal, n)), "mini: runs / n");
    let counted = format!("{} here, not {}", grouped(runs.records), grouped(runs.all));
    let gate = "src/open.rs:2272-2292; src/runs.rs:30, CAP; block: runs.records, runs.all";
    f.line(format!("mibz2 {RELEASE}, src/open.rs. A run counts once for every 127 rows: {counted}"), gate);

    f.scene = "Tour";
    f.line(format!("{} hops", capital(m)), "mini: open.tour");
    f.line(format!("Match the letters once more, now only {six}."), "mini: open.links");
    f.line(format!("{} hops instead of {n} steps.", capital(m)), "mini: open.tour, walk");
    f.line(real.clone(), "block: n");
    let whole = format!("the whole walk, from the text’s first word to its last, in {} parts", block.parts.hops.len());
    f.line(whole, "block: parts.hops, parts.order");
    let order = "Each part starts at a kept row. In the end the parts are put in the text’s order.";
    let told = format!("A line is {} hops. {order} mibz2 {RELEASE}, src/open/out_tail_tour.rs", grouped(hops / 8));
    f.line(told, "block: open.hops, over the eight lines of the picture; src/open/out_tail_tour.rs");
    f.line("1 waits, the others go", "the first walker's number");
    f.count(0, hops, "hop", "hops", "block: parts.hops, open.hops");
    f.line(
        format!("On the real block, {} hops: twelve walkers take turns on one thread.", grouped(hops)),
        "block: open.hops; src/open/out_tail_tour.rs",
    );

    f.scene = "Settle";
    f.line("A short word takes a 16-byte copy. The next one covers the spare bytes.", hop);
    f.line("16 bytes", hop);
    let first = (1..n).find(|&k| mini.open.retained.contains(&mini.walk[k])).expect("a second kept row");
    f.line(format!("{} spare", 16 - first), "mini: walk, open.retained; 16 less the first word");
    let more = word(run.count as usize);
    f.line(format!("The last word is a count: {more} more of the letter before it."), "mini: rle1; open.links");
    f.line(format!("{n} bytes of the block"), "mini: block");
    f.line(format!("{} letters of the text", text.len()), "mini: text");
    let sums: Vec<String> = (0..=text.len()).map(|k| checksum(&text.as_bytes()[..k])).collect();
    assert_eq!(sums.last(), Some(&mini.crc));
    f.add(Shown::Values { what: "the checksum of the letters so far", all: sums }, "mini: text; crc, as stored");
    f.line(format!("{n} steps, one after another"), "mini: walk");
    f.line(format!("{joins} joins, then {} hops", mini.open.tour.len()), "mini: open.steps, open.tour");
    let waits = format!("The same bytes, by another path: {joins} joins, then {six} waits instead of {n}.");
    f.line(waits, "mini: open.steps, open.tour, walk");

    f.scene = "Work";
    f.line(small, "mini: n");
    f.line(real_long, "block: n, open.limit");
    f.line(real.clone(), "block: n");
    f.line(format!("A real block: of {rows} rows, {} are kept.", grouped(kept)), "block: n, open.m");
    f.line(format!("a table of all rows, four bytes each: {:.1} MB", megabytes(4 * block.n)), "block: n");
    f.line(format!("a table of the kept rows: {:.2} MB", megabytes(4 * kept)), "block: open.m");
    f.line(format!("{} hops, one for each kept row", grouped(hops)), "block: open.hops");
    f.line("2 to 16", hop);
    f.line("17 or more", hop);
    let (codes, bytes) = (&block.codes, &block.code_bytes);
    for (part, whole, source) in [
        (codes.letter, hops, "block: codes.letter / open.hops"),
        (codes.short, hops, "block: codes.short / open.hops"),
        (codes.long, hops, "block: codes.long / open.hops"),
        (bytes.letter, block.n, "block: code_bytes.letter / n"),
        (bytes.short, block.n, "block: code_bytes.short / n"),
        (bytes.long, block.n, "block: code_bytes.long / n"),
    ] {
        f.line(format!("{:.1}%", percent(part, whole)), source);
    }
    assert!(codes.letter > hops / 2);
    let most = format!(
        "Most hops write one letter. {:.1}% of them write {:.0}% of the text.",
        percent(codes.long, hops),
        percent(bytes.long, block.n)
    );
    f.line(most, "block: codes, code_bytes");
    let often = &block.words[0];
    f.line(format!("These {} letters are written {} times.", often.bytes, often.links), "block: words[0]");
    f.count(0, often.links, "place", "places", "block: words[0].at");
    f.fact("stored once", "block: words[0].bands", often.bands.len() == 1);
    for start in (0..often.text.len()).step_by(64) {
        f.line(&often.text[start..(start + 64).min(often.text.len())], "block: words[0].text");
    }
    let c = &bench.costs;
    assert_eq!((c.threads, c.copies), (1, 4));
    f.line("The whole Wikidata file, four times over", "bench: costs.copies");
    let shares = format!("mibz2 {}, one thread, {machine}. Shares of its time, rounded", bare(&c.version));
    f.line(shares, "bench: costs");
    let s = &c.share;
    let (unpack, settle) = (s.huffman + s.mtf, s.settle);
    let (map, follow) = (s.pass1 + s.induction + s.wiring, s.chase + s.spelling);
    for (share, source) in [
        (unpack, "bench: costs.share, huffman + mtf"),
        (map, "bench: costs.share, pass1 + induction + wiring"),
        (follow, "bench: costs.share, chase + spelling"),
        (settle, "bench: costs.share.settle, rle1 + crc"),
    ] {
        f.line(format!("{share:.0}%"), source);
    }
    f.line(format!("{:.0}% the same, whatever the walk", unpack + settle), "bench: costs.share, huffman + mtf + settle");
    f.line(format!("{:.0}% the joins, the hops and their words", map + follow), "bench: costs.share, the other five");
    let tenth = (9.5..10.5).contains(&(block.n as f64 / hops as f64));
    f.fact(
        "Ten times fewer steps is not ten times faster: building the map takes time, and the rest stays.",
        "block: open.hops / n",
        tenth,
    );

    f.scene = "Lanes";
    f.fact("Three ways to call it", "a name, not a measurement", true);
    f.fact("One decoder, three calls. Each waits for something different.", "src/read.rs, src/parallel.rs, src/lib.rs", true);
    f.add(Shown::Numbers((1..=40).collect()), "numbers of blocks, and of threads on the axis");
    let packed = bench.copy_bytes as f64 / bench.copy_compressed as f64;
    f.line(format!("Speeds: Wikidata JSON, packed {packed:.0} to 1"), "bench: copy_bytes / copy_compressed");
    let r = &bench.readers;
    for (k, workers) in [(2, "three workers"), (4, "mibz2 starts seven workers")] {
        assert!(workers.contains(word(r.stream_workers[k])), "{workers}: the data say {}", r.stream_workers[k]);
        f.line(format!("{} threads asked for: {workers}", word(r.threads[k])), "bench: readers.threads, readers.stream_workers");
    }
    f.line("8 GB/s", "the axis");
    let (copies, pinned) = (word(r.copies), word(r.pinned));
    let curves = format!("{copies} copies in memory, blocks lent, {machine}, pinned up to {pinned} threads");
    let model = format!("Lanes: a model, every block alike. Curves: {curves}");
    f.line(&model, "bench: readers");
    f.line(format!("{model}. One thread’s limit: {}", bare(&bench.scanner.version)), "bench: readers; scanner");
    f.line(format!("at most {:.1} GB/s", bench.scanner.ceiling), "bench: scanner.ceiling");
    let flat = r.threads[3] == 8 && r.stream[4] / r.stream[3] < 1.02 && r.stream[3] / r.stream[2] > 1.5;
    f.fact("From eight threads on, the workers wait for that one thread.", "bench: readers.stream; scanner.ceiling", flat);
    f.fact("0.5.36: unchanged", "bench: changed.stream_10", (bench.changed.stream_10 - 1.0).abs() < 0.005);
    f.line("up to three threads:", "src/parallel.rs:700-742, 3209-3211: the map from four threads on");
    f.line(format!("{} threads", word(r.threads[4])), "bench: readers.threads");
    let level = r.in_memory[4..].iter().all(|v| (v / r.in_memory[4] - 1.0).abs() < 0.02);
    f.fact("all ten cores busy", "bench: readers.in_memory, readers.in_memory_cores_busy", level && r.in_memory_cores_busy > 9.5);
    f.fact("With few threads, 0.5.35 still took the stream’s way.", "CHANGELOG.md", BEFORE == "0.5.35");
    let faster = |k: usize| 1.0 / bench.changed.in_memory[k];
    assert!(faster(0) < faster(1) && faster(1) < faster(2));
    let times = format!("{:.1} to {:.1} times", faster(0), faster(2));
    f.line(format!("{RELEASE}: {times} as fast"), "bench: changed.in_memory");
    f.line(format!("as {BEFORE}, up to three threads"), "bench: changed.in_memory, its first three");
    f.line(format!("{model}. {times}: {} copy", word(bench.changed.copies)), "bench: readers; changed");
    f.line("On Linux, with an Intel or AMD processor and, as a rule, at least eight cores.", "src/parallel.rs:3565-3747; src/lib.rs:1262");
    let whole = bench.whole.sizes.iter().find(|s| s.copies == 4).expect("four copies").after;
    f.line(format!("About {whole:.0} GB/s, and nothing until the end."), "bench: whole.sizes, four copies, after");
    f.fact("the first two calls:", "src/read.rs, src/parallel.rs", true);
    let ten = (bench.whole.threads, "new page, by ten threads", "new pages, by ten threads");
    assert_eq!(word(ten.0), "ten");
    f.count(0, bench.touch.output_pages, ten.1, ten.2, "bench: touch.output_pages");
    let pages = format!("{} copies, 4 KiB a page, {machine}", capital(bench.touch.copies));
    f.line(format!("{pages}. The small buffers with four threads"), "bench: touch");
    let sizes = &bench.whole.sizes;
    let thrice: Vec<usize> = sizes.iter().map(|s| s.copies).collect();
    f.fact("×1, ×4, ×8: one file of Wikidata JSON, once, four and eight times over.", "bench: whole.sizes, copies", thrice == [1, 4, 8]);
    for (k, size) in sizes.iter().enumerate() {
        f.line(format!("×{}", size.copies), "bench: whole.sizes, copies of the corpus");
        let mb = megabytes(size.bytes);
        let bytes = if mb < 1000.0 { format!("{mb:.0} MB") } else { format!("{:.2} GB", mb / 1000.0) };
        f.line(if k == 0 { format!("{bytes} decoded") } else { bytes }, "bench: whole.sizes, bytes");
        if (size.after / size.before - 1.0).abs() < 0.02 {
            f.line(format!("{:.1} GB/s, as before", size.after), "bench: whole.sizes, before and after");
        } else {
            f.line(format!("{:.1} GB/s", size.before), "bench: whole.sizes, before");
            f.line(format!("{:.1} GB/s", size.after), "bench: whole.sizes, after");
        }
    }
    let alone = format!("The call alone, {} threads, not pinned, {machine}. Not the clock of the curves", word(bench.whole.threads));
    f.line(alone, "bench: whole");
    let limit = bench.whole.limit_bytes >> 30;
    f.line(format!("{limit} GiB of result"), "bench: whole.limit_bytes; src/placed");
    f.line(BEFORE, "CHANGELOG.md");
    f.line(RELEASE, "CHANGELOG.md");
    f.line(format!("Past {limit} GiB of result, {BEFORE} had to start again. {RELEASE} does not."), "bench: whole; CHANGELOG.md");

    f.scene = "Guide";
    f.line("after 4 MiB of input,", "src/read.rs:14, CHUNK");
    let search = "Only on x86-64 Linux, as a rule with eight or more cores, do the second and third search; elsewhere they read in order, like the first.";
    f.line(search, "src/parallel.rs:3565-3747; src/lib.rs:1262");
    f.line(format!("mibz2 {RELEASE}"), "Cargo.toml of the release");

    f.scene = "Close";
    let recorded = "Texts, counts and speeds come from recorded runs. The lanes are a model.";
    f.line(format!("mibz2 {RELEASE}. {recorded}"), "Cargo.toml of the release; fixtures/");
    let mut left = left_out();
    f.all.retain(|f| f.needs().is_none_or(|line| !left.remove(&(f.scene, line))) && f.scene != "Loop");
    assert!(left.iter().all(|(scene, _)| *scene == "Loop"), "left out, but not a figure: {left:?}");
    f.all
}

/// What the scenes can draw or once said, and [`crate::cut`] does not show: a scene and a line, with a tab between.
fn left_out() -> BTreeSet<(&'static str, String)> {
    include_str!("left_out.tsv").lines().filter_map(|l| l.split_once('\t')).map(|(scene, line)| (scene, line.to_owned())).collect()
}
