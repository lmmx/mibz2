//! One sequential work area, the normal scanner and independent libbzip2 bytes.
#![forbid(unsafe_code)]
use super::{candidates, valid, Buffer, Decode, Decoder};
use crate::open::{gate, links_audit};
use gate::Trial;

fn counts(c: links_audit::Counts) -> [usize; 10] {
    [
        c.ranks,
        c.links,
        c.bands,
        c.baseline_keys,
        c.aa,
        c.chunk_cross,
        c.epoch_cross,
        c.recovered,
        c.keys,
        c.probes,
    ]
}

fn route(buf: &Buffer) -> &'static str {
    if buf.program.as_ref().is_some_and(|pr| pr.len != 0) {
        assert!(buf.settled_crc.is_none());
        "program"
    } else if buf.settled_crc.is_some() {
        "settled"
    } else if buf.runs.is_empty() {
        "literal"
    } else {
        "runs"
    }
}

pub fn audit_blocks(input: &[u8], mut expected: impl std::io::Read) {
    let bits = candidates(input, 1).expect("candidate scan");
    let decode = Decode::new(input, &bits, 1).expect("metadata");
    let mut decoder = Decoder::default();
    let mut buf = Buffer::default();
    let mut plans = Vec::new();
    let mut dst = Vec::new();
    let mut truth = Vec::new();
    let _ = links_audit::take();
    println!("block bit end level crc len route ranks links bands baseline_keys aa chunk_cross epoch_cross recovered keys probes attempt entered graph tape budget need short run_enter run_tape vetoes");
    let trials = [
        Trial::Ordinary,
        Trial::Wired,
        Trial::Taped,
        Trial::Deep,
        Trial::Ordinary,
    ];
    for (i, (&bit, &level)) in bits.iter().zip(&decode.levels).enumerate() {
        let mut ordinary = None;
        for (attempt, &trial) in trials.iter().enumerate() {
            assert_eq!(counts(links_audit::take()), [0; 10]);
            gate::start(trial);
            let p = decoder
                .plan(input, bit, level, &mut buf, decode.k)
                .unwrap_or_else(|| panic!("plan {i} at bit {bit}, attempt {attempt}"));
            assert_eq!(p.level, level);
            let path = route(&buf);
            let c = links_audit::take();
            let t = gate::finish(c.ranks, path == "program");
            let fields = (p.end, p.level, p.crc, p.len, counts(c));
            match ordinary {
                None => {
                    assert_eq!(attempt, 0);
                    ordinary = Some((fields, path, t));
                    truth.resize(p.len, 0);
                    expected
                        .read_exact(&mut truth)
                        .expect("reference truncated");
                }
                Some((f, old_path, old_t)) => {
                    assert_eq!(fields, f, "plan or writer changed at {i}/{attempt}");
                    if trial == Trial::Ordinary {
                        assert_eq!((path, t), (old_path, old_t));
                    }
                }
            }
            dst.resize(p.len, 0);
            // The poison differs from every byte we expect, including repeated data.
            for (byte, &original) in dst.iter_mut().zip(&truth) {
                *byte = !original;
            }
            let sum = buf.finish(&mut dst, decode.k).expect("finish");
            assert_eq!(sum, p.crc, "block CRC {i}/{attempt}");
            if let Some(j) = dst.iter().zip(&truth).position(|(a, b)| a != b) {
                panic!("different byte {j} in block {i} at bit {bit}, attempt {attempt}");
            }
            print!(
                "{i} {bit} {} {} {:08x} {} {path}",
                p.end, p.level, p.crc, p.len
            );
            for v in counts(c) {
                print!(" {v}");
            }
            println!(
                " {attempt} {} {} {} {} {} {} {} {} {}",
                t.rank_entries,
                t.rank_graph,
                t.rank_record,
                t.budget,
                t.need,
                u8::from(t.short),
                t.run_entries,
                t.run_record,
                t.vetoes,
            );
            if (attempt == 0 && t.rank_record == 0) || attempt == trials.len() - 1 {
                plans.push(Some(p));
                break;
            }
        }
    }
    assert_eq!(expected.read(&mut [0]).unwrap(), 0, "trailing reference");
    assert_eq!(plans.len(), bits.len());
    assert!(valid(input, &bits, &plans));
}
