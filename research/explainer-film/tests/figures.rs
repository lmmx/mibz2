//! Every figure on screen is in the table of figures, which is worked out from the recorded data.

use mibz2_film::Film;
use mibz2_film::figures::{figures, numeric, table};
use mibz2_film::seen::said;
use mibz2_film::trace::Trace;

#[test]
fn every_figure_on_screen_has_a_source() {
    let trace = Trace::load();
    let known = figures(&trace);
    let mut faults = Vec::new();
    let all = said(&Film::new(trace), 0.1);
    for (scene, lines) in &all {
        for (line, (from, to)) in lines {
            if numeric(line) && !known.iter().any(|f| f.scene == *scene && f.allows(line)) {
                faults.push(format!("{scene} {from:.1}-{to:.1}: not in the table: {line}"));
            }
        }
    }
    for f in &known {
        if let Some(line) = f.needs() {
            let shown = all.iter().any(|(scene, lines)| *scene == f.scene && lines.contains_key(&line));
            if !shown {
                faults.push(format!("{}: in the table, never on screen: {line}", f.scene));
            }
        }
    }
    assert!(faults.is_empty(), "\n{}", faults.join("\n"));
}

#[test]
fn the_written_table_is_this_one() {
    let kept = include_str!("../FIGURES.md");
    assert!(table(&Trace::load()) == kept, "FIGURES.md is out of date: cargo run --release --bin words figures > FIGURES.md");
}
