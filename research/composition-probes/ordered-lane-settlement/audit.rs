//! Independent materialization audit. Vec splices model the two orders, not
//! FlatTape's linked-list implementation. Each put gets a unique birth ID.
#![forbid(unsafe_code)]
mod common;
mod flat_pairs;
use common::{Column, Strip};
use std::cmp::Ordering;
use std::collections::BTreeMap;

#[derive(Default)]
struct Word {
    len: usize,
    uses: usize,   // consumed by another put
    sealed: usize, // appears on the final active list
    born: usize,
    last: usize,
    disjoint_pair: bool,
}

#[derive(Default)]
struct Tape {
    words: Vec<Word>, // 0 = empty, 1 = any initial atom
    survey: bool,
    step: usize,
}

impl Tape {
    fn join(&mut self, a: usize, b: usize) -> usize {
        // The survey materializes every nonempty result. FlatTape forwards
        // the other operand on empty, without reading its payload.
        if (a == 0 || b == 0) && (!self.survey || a == b) {
            return a.max(b);
        }
        for id in [a, b] {
            self.words[id].uses += 1;
            self.words[id].last = self.step;
        }
        let len = self.words[a].len + self.words[b].len;
        assert!(len > 0);
        self.words.push(Word {
            len,
            born: self.step,
            ..Word::default()
        });
        self.words.len() - 1
    }
}

type Counts = BTreeMap<&'static str, usize>;

fn simulate(
    c: &Column<'_>,
    strips: &[Strip],
    survey: bool,
    mut pairs: Option<&mut flat_pairs::Audit>,
) -> Counts {
    let n = c.bytes.len();
    let mut tape = Tape {
        survey,
        words: vec![
            Word::default(),
            Word {
                len: 1,
                ..Word::default()
            },
        ],
        ..Tape::default()
    };
    let mut width: Vec<_> = strips.iter().map(|s| s.width).collect();
    let mut labels = vec![1; strips.len()];
    let m = n - width.iter().sum::<usize>();
    let mut partition = |image: bool| {
        let mut order = Vec::new();
        let mut gaps = Vec::new();
        let pos = |i: usize| {
            if image {
                strips[i].image
            } else {
                strips[i].start
            }
        };
        let mut ids: Vec<_> = (0..strips.len()).collect();
        ids.sort_unstable_by_key(|&i| pos(i));
        let mut end = 0;
        for i in ids.into_iter().chain([strips.len()]) {
            let x = if i == strips.len() { n } else { pos(i) };
            assert!(x >= end);
            if x > end {
                let g = width.len();
                gaps.push(g);
                order.push(g);
                labels.push(0);
                width.push(x - end);
            }
            if i < strips.len() {
                order.push(i);
                end = x + strips[i].width;
            }
        }
        (order, gaps)
    };
    let (domain, mut bot) = partition(false);
    let (image, mut top) = partition(true);
    top.extend(domain);
    bot.extend(image);
    let mut counts = Counts::from([
        ("m", m),
        ("init_nodes", top.len()),
        ("strips", strips.len()),
    ]);
    // A1 uses the one-step schedule exactly on certified widths.
    assert!(survey || width.iter().all(|&w| w <= 32768));
    if let Some(p) = &mut pairs {
        p.init(c, strips, width.len());
    }
    let mut left = n;
    let mut self_close = 0;
    let mut pending: Option<usize> = None;
    while left != 0 {
        let x = *top.last().unwrap();
        let y = *bot.last().unwrap();
        let (a, b) = (width[x], width[y]);
        tape.step += 1;
        assert!(a.min(b) <= left);
        left -= a.min(b);
        let previous = pending.take();
        if x == y {
            self_close += 1;
            top.pop();
            bot.pop();
            continue;
        }
        // Online check only. Can a pending fresh put be consumed and
        // retired on this very step? The smaller operand dies, both die
        // on equal widths. Do not count a shared parent or overlapping
        // pairs. No later liveness information enters the decision.
        let (u, v) = (labels[x], labels[y]);
        let w = tape.join(u, v);
        if let Some(p) = &mut pairs {
            p.step(x, y, if a <= b { x } else { y });
        }
        if u != 0 && v != 0 {
            if let Some(p) = previous.filter(|&p| (p == u && a <= b) || (p == v && b <= a)) {
                tape.words[p].disjoint_pair = true;
            } else {
                pending = Some(w);
            }
        }
        match a.cmp(&b) {
            Ordering::Less => {
                top.pop();
                let i = top.iter().rposition(|&t| t == y).unwrap();
                top.insert(i + 1, x);
                width[y] -= a;
                labels[x] = w;
            }
            Ordering::Greater => {
                bot.pop();
                let i = bot.iter().rposition(|&t| t == x).unwrap();
                bot.insert(i + 1, y);
                width[x] -= b;
                labels[y] = w;
            }
            Ordering::Equal => {
                top.pop();
                bot.pop();
                let i = top.iter().rposition(|&t| t == y).unwrap();
                top[i] = x;
                labels[x] = w;
            }
        }
    }
    assert_eq!(top.iter().map(|&t| width[t]).sum::<usize>(), m);
    assert_eq!(top.len(), bot.len());
    if let Some(p) = pairs {
        p.finish(c, strips, &top, &bot, &width);
    }
    let mut sealed = 0;
    for &i in &bot {
        let w = &mut tape.words[labels[i]];
        w.sealed += 1;
        sealed += w.len;
    }
    counts.extend([
        ("steps", tape.step),
        ("self_close", self_close),
        ("final_nodes", bot.len()),
        ("seal_bytes", sealed),
        ("puts", tape.words.len() - 2),
        ("seal_atoms", tape.words[1].sealed),
    ]);
    for w in &tape.words[2..] {
        if w.disjoint_pair {
            assert_eq!((w.uses, w.sealed, w.last - w.born), (1, 0, 1));
            *counts.entry("disjoint_pairs").or_default() += 1;
            *counts.entry("disjoint_bytes").or_default() += w.len;
        }
        let bucket = match (w.sealed > 0, w.uses > 0) {
            (false, false) => "unused",
            (true, false) => "seal_only",
            (true, true) => "both",
            (false, true) => "consumed_only",
        };
        *counts.entry(bucket).or_default() += w.len;
        *counts.entry("put_bytes").or_default() += w.len;
        *counts.entry("read_bytes").or_default() += w.len * w.uses;
        if w.sealed == 0 && w.uses == 1 {
            *counts.entry("single_use").or_default() += w.len;
            if w.last == w.born + 1 {
                *counts.entry("next_step").or_default() += w.len;
            }
        }
    }
    for bucket in [
        "disjoint_pairs",
        "disjoint_bytes",
        "unused",
        "consumed_only",
        "seal_only",
        "both",
        "single_use",
        "next_step",
    ] {
        counts.entry(bucket).or_default();
    }
    assert_eq!(
        counts["put_bytes"],
        counts["unused"] + counts["seal_only"] + counts["consumed_only"] + counts["both"]
    );
    counts
}

fn main() {
    let mut totals = [Counts::new(), Counts::new()];
    let mut differences = 0;
    let mut audit = match std::env::args().nth(2).as_deref() {
        Some("--pairs") => Some(flat_pairs::Audit::default()),
        None => None,
        _ => panic!("optional argument is --pairs"),
    };
    common::visit(|c: Column<'_>, k| {
        c.reference(k);
        let prod = c.strips(false);
        let survey = c.strips(true);
        differences += usize::from(prod.len() != survey.len());
        for (i, strips) in [prod, survey].iter().enumerate() {
            let stats = simulate(
                &c,
                strips,
                i == 1,
                if i == 0 { audit.as_mut() } else { None },
            );
            if i == 0 {
                for key in [
                    "m",
                    "init_nodes",
                    "final_nodes",
                    "strips",
                    "steps",
                    "self_close",
                    "puts",
                    "put_bytes",
                ] {
                    assert_eq!(stats[key], c.census[key], "block {} {key}", c.id);
                }
            }
            for (key, value) in stats {
                *totals[i].entry(key).or_default() += value;
            }
        }
    });
    if let Some(p) = audit {
        p.report();
        return;
    }
    println!("blocks_with_short_split\t{differences}");
    println!("metric\tforward_empty\tsurvey");
    for key in totals[0].keys() {
        println!("{key}\t{}\t{}", totals[0][key], totals[1][key]);
    }
}
