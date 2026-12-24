//! Standalone reference and cost interpreter. See replay.py.
#![forbid(unsafe_code)]
#[cfg(test)]
mod direct;
mod eliminate;
mod oracle;
mod phrase;
mod singleton;
#[cfg(test)]
mod tests;
mod visits;
#[cfg(test)]
mod zipper;

use eliminate::{measure, Counts};
use mibz2::{
    block::Symbols,
    crc::crc32,
    rle::unrle,
    runs::{self, Runs},
    stream::{Event, Scanner, SliceSource},
    ErrorKind, Kernels,
};
use oracle::Original;
use phrase::{construct, Parse, ARMS};

/// Open admission on the original records. The reference still
/// constructs U on fallback blocks when auditing a proposal.
fn route(b: &Symbols, n: usize, records: usize, c: Counts) -> &'static str {
    if !runs::takes_runs(b) {
        "non_open_col_segmented"
    } else if records * 64 < n || 100 * records >= 21 * n {
        "non_open_runs_segmented"
    } else if records * 10 < n {
        "open_outright"
    } else if c.m <= (n * 27 / 100).min(256000) && c.strips <= 16384 {
        "open_dense"
    } else {
        "non_open_cap_reject_segmented"
    }
}
fn finish(coded: &[u8], expected: u32, k: Kernels) -> Result<Vec<u8>, ErrorKind> {
    let mut out = Vec::new();
    unrle(coded, &mut out, k)?;
    let computed = crc32(&out, k);
    if computed != expected {
        return Err(ErrorKind::BlockCrc {
            stored: expected,
            computed,
        });
    }
    Ok(out)
}

fn audit(data: &[u8], corpus: &str, split: &str, arms: &[Parse], quick: bool) {
    let k = Kernels::detect();
    let stock = mibz2::decode(data).unwrap();
    let mut scanner = Scanner::new(SliceSource(data));
    let mut runs = Runs::default();
    let (mut checked, mut open, mut begin) = (0, 0, 0);
    let mut syms = Vec::new();
    while let Event::Block {
        index, symbols: b, ..
    } = scanner.next(syms).unwrap()
    {
        let n = runs::front(&b, &mut runs, k).unwrap();
        let records = runs.records();
        let p = b.orig_ptr as usize;
        assert!(p < n);
        let control = construct(records, p, ARMS[0]);
        let c0 = measure(&control);
        assert_eq!(c0.records, records.len());
        let route = route(&b, n, records.len(), c0);
        let is_open = route.starts_with("open_");
        let part = if corpus != "wikidata" {
            "guard"
        } else if open < 117 {
            "train"
        } else {
            "hold"
        };
        open += usize::from(is_open);
        let original = Original::new(records, p);
        let bytes = original.walk();
        let raw = finish(&bytes, b.crc, k).unwrap();
        assert_eq!(&stock[begin..begin + raw.len()], raw);
        begin += raw.len();
        if split == "singleton" {
            let (u, d) = singleton::transplant(records, p, singleton::TARGET);
            singleton::check(&original, &u, singleton::TARGET);
            let coded = u.walk(n);
            assert_eq!(coded, bytes);
            assert_eq!(finish(&coded, b.crc, k).unwrap(), raw);
            let c = measure(&u);
            assert!(c0.m <= c.m + d.exterior_thin + 1);
            let edited = if is_open {
                visits::census(&u, c, &bytes, raw.len())
            } else {
                [0; 9]
            };
            print!("{corpus}\t{index}\t{part}\t{route}\tC");
            for v in [
                n,
                raw.len(),
                p,
                records.len(),
                control.runs.len(),
                d.exterior_thin,
                d.unchanged_runs,
                d.middle_runs,
                d.quotas,
                d.aligned,
                d.joins,
                d.deleted,
                u.n,
                u.p,
                u.skip,
                u.words.len(),
                u.runs.len(),
                c.records,
                c.m,
                c.strips,
                c.steps,
                c.bands,
                c.long_spells,
                edited[5],
                edited[7],
                edited[8],
            ] {
                print!("\t{v}");
            }
            println!();
            checked += 1;
        }
        if part == split || (is_open && split == "visits") {
            for &parse in arms {
                let other;
                let u = if parse.arm == "id" {
                    &control
                } else {
                    other = construct(records, p, parse);
                    &other
                };
                let c = if parse.arm == "id" { c0 } else { measure(u) };
                if split == "visits" {
                    print!("{index}\t{part}\t{}\t{}", parse.arm, u.skip);
                    for v in visits::census(u, c, &bytes, raw.len()) {
                        print!("\t{v}");
                    }
                    println!();
                    continue;
                }
                original.check(u, parse);
                let coded = u.walk(n);
                assert_eq!(coded, bytes);
                assert_eq!(finish(&coded, b.crc, k).unwrap(), raw);
                let w = &u.work;
                print!("{corpus}\t{index}\t{part}\t{route}\t{}", parse.arm);
                for v in [
                    n,
                    raw.len(),
                    p,
                    b.syms.len(),
                    records.len(),
                    w.input_runs,
                    w.letters,
                    w.fragments,
                    w.holes,
                    w.supply,
                    w.aligned,
                    w.joins_d,
                    w.joins_k,
                    w.merges,
                    w.internal,
                    w.dict,
                    w.largest,
                    w.multi,
                    u.n,
                    u.p,
                    u.skip,
                    u.words.len(),
                    u.runs.len(),
                    c.records,
                    c.m,
                    c.strips,
                    c.init_nodes,
                    c.final_nodes,
                    c.steps,
                    c.self_close,
                    c.bot_wins,
                    c.top_wins,
                    c.equal,
                    c.puts,
                    c.put_bytes,
                    c.bands,
                    c.long_bands,
                    c.long_spells,
                    c.long_bytes,
                    c.closed_bytes,
                    c.widest,
                ] {
                    print!("\t{v}");
                }
                println!();
            }
            checked += 1;
        }
        if quick && checked >= 4 {
            break;
        }
        if part == "train" && split == "train" && open == 117 {
            break;
        }
        syms = b.syms;
    }
    if !quick && split != "train" {
        assert_eq!(begin, stock.len());
    }
    eprintln!(
        "{corpus} {split} {checked} blocks x {} arms verified",
        arms.len()
    );
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let arms: Vec<_> = ARMS
        .iter()
        .copied()
        .filter(|p| args[1].split(',').any(|arm| arm == p.arm))
        .collect();
    assert_eq!(arms.len(), args[1].split(',').count());
    if args[2] == "singleton" {
        println!("corpus\tblock\tsplit\troute\tarm\tn\tout_bytes\tp\tinput_records\tinput_runs\texterior_thin\tunchanged_runs\tmiddle_runs\tquotas\taligned\tjoins\tdeleted\ttokens\tprimary\tskip\talphabet\truns\trecords\tm\tstrips\tsteps\tbands\tsealed_long\tlong_spells\tedits\ttail");
    } else if args[2] == "visits" {
        println!("block\tsplit\tarm\tskip\tm\tsealed_long\tcut_long\tpromotions\tdemotions\tpost_long\tpost_long_bytes\tedits\ttail");
    } else {
        println!("corpus\tblock\tsplit\troute\tarm\tn\tout_bytes\tp\tsyms\tinput_records\tinput_runs\tletters\tfragments\tholes\tsupply\taligned\tjoins_d\tjoins_k\tmerges\tinternal\tdict\tlargest\tmulti\ttokens\tprimary\tskip\talphabet\truns\trecords\tm\tstrips\tinit_nodes\tfinal_nodes\tsteps\tself_close\tbot_wins\ttop_wins\tequal\tputs\tput_bytes\tbands\tlong_bands\tlong_spells\tlong_bytes\tclosed_bytes\twidest");
    }
    for pair in args[3..].chunks_exact(2) {
        audit(
            &std::fs::read(&pair[1]).unwrap(),
            &pair[0],
            &args[2],
            &arms,
            std::env::var_os("QUICK").is_some(),
        );
    }
}
