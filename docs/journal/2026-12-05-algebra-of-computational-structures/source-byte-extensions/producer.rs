// Checker-only hooks compiled into a disposable copy of the production crate.
// Pair collection runs on real construction events, before the normal emitter.
use super::{long_word, INLINE, LONG};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

#[derive(Default)]
struct Audit {
    retained: Vec<u8>,
    joins: Vec<Vec<u8>>,
    rules_checked: bool,
    // (source byte, native dictionary code, actual wiring bucket) occurrences.
    pairs: BTreeMap<(u8, u32, u8), u32>,
    last_bucket: Option<u8>,
    prefix: PathBuf,
}

thread_local! {
    static AUDIT: RefCell<Audit> = RefCell::new(Audit::default());
}

pub(super) fn retain(first: u32, width: u32, byte: u8) {
    AUDIT.with_borrow_mut(|audit| {
        assert_eq!(first as usize, audit.retained.len());
        audit.retained.resize((first + width) as usize, byte);
    });
}

pub(super) fn join(id: u32, left: u32, right: u32, len: u32) {
    AUDIT.with_borrow_mut(|audit| {
        assert_eq!(id as usize, 257 + audit.joins.len());
        let mut word = Vec::with_capacity(len as usize);
        for child in [left, right] {
            assert!(child > 0 && child < id);
            if child <= 256 {
                word.push((child - 1) as u8);
            } else {
                word.extend_from_slice(&audit.joins[(child - 257) as usize]);
            }
        }
        assert_eq!(word.len(), len as usize);
        audit.joins.push(word);
    });
}

// Read the frozen four-u32 arena format before expansion can memoize offsets.
// Short rules are checked directly. Each long rule uses only children whose
// stored representation has already been verified, establishing the full DAG
// spelling by induction independently of the join arguments.
pub(super) fn check_rules(arena: &[u32]) {
    AUDIT.with_borrow_mut(|audit| {
        assert!(!audit.rules_checked);
        assert_eq!(arena.len(), 4 * audit.joins.len());
        for (index, record) in arena.chunks_exact(4).enumerate() {
            let tag = record[3];
            let mut expanded = Vec::new();
            if tag >> 28 == 0 {
                let length = (tag >> 24) as usize;
                assert!((2..16).contains(&length));
                for field in record {
                    expanded.extend_from_slice(&field.to_le_bytes());
                }
                expanded.truncate(length);
            } else {
                assert_eq!(tag, u32::MAX, "rule already memoized");
                let length = record[2] as usize;
                assert!(length >= 16);
                for &child in &record[..2] {
                    assert!(child > 0 && (child as usize) < index + 257);
                    if child <= 256 {
                        expanded.push((child - 1) as u8);
                    } else {
                        expanded.extend_from_slice(&audit.joins[(child - 257) as usize]);
                    }
                }
                assert_eq!(expanded.len(), length);
            }
            assert_eq!(expanded, audit.joins[index], "raw rule differs at {index}");
        }
        audit.rules_checked = true;
    });
}

pub(super) fn band(start: usize, span: usize, code: u32, bucket: u8) {
    AUDIT.with_borrow_mut(|audit| {
        assert!(audit.last_bucket.is_none_or(|previous| previous <= bucket));
        audit.last_bucket = Some(bucket);
        for &source_byte in &audit.retained[start..start + span] {
            *audit.pairs.entry((source_byte, code, bucket)).or_default() += 1;
        }
    });
}

fn writer(prefix: &Path, extension: &str) -> BufWriter<File> {
    BufWriter::new(File::create_new(prefix.with_extension(extension)).unwrap())
}

fn record(f: &mut impl Write, word: &[u8]) {
    f.write_all(&u32::try_from(word.len()).unwrap().to_le_bytes()).unwrap();
    f.write_all(word).unwrap();
}

pub(super) fn finish(m: u32, lens: &[u8], inline: &[[u8; INLINE]], spelling: &[u8]) {
    AUDIT.with_borrow(|audit| {
        assert!(audit.rules_checked);
        assert_eq!(audit.retained.len(), m as usize);
        assert_eq!(audit.pairs.values().copied().sum::<u32>(), m);
        let mut inventory = BTreeMap::<Vec<u8>, u32>::new();
        for (&(prefix, code, bucket), &copies) in &audit.pairs {
            let i = code as usize;
            let q = if lens[i] == LONG {
                long_word(&inline[i], spelling)
            } else {
                &inline[i][..lens[i] as usize]
            };
            assert_eq!(q.last(), Some(&bucket));
            let mut wide = Vec::with_capacity(1 + q.len());
            wide.push(prefix);
            wide.extend_from_slice(q);
            *inventory.entry(wide).or_default() += copies;
        }

        let mut words = writer(&audit.prefix, "words");
        let mut counts = writer(&audit.prefix, "counts");
        for (wide, count) in inventory {
            record(&mut words, &wide);
            counts.write_all(&count.to_le_bytes()).unwrap();
        }
        let mut rules = writer(&audit.prefix, "rules");
        for word in audit.joins.iter().collect::<BTreeSet<_>>() {
            record(&mut rules, word);
        }
        words.flush().unwrap();
        counts.flush().unwrap();
        rules.flush().unwrap();
    });
}

pub(crate) fn run() {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [blocks, output] = args.as_slice() else { panic!("expected block and output directories") };
    fs::create_dir(output).unwrap();
    let mut inputs: Vec<_> = fs::read_dir(blocks).unwrap().map(|entry| entry.unwrap().path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "coded")).collect();
    inputs.sort();
    assert_eq!(inputs.len(), 431);
    for path in inputs {
        AUDIT.with_borrow_mut(|audit| *audit = Audit {
            prefix: output.join(path.file_stem().unwrap()),
            ..Audit::default()
        });
        let compressed = fs::read(&path).unwrap();
        let decoded = crate::decode_with::<crate::bwt::OpenCells>(&compressed, crate::Kernels::detect()).unwrap();
        AUDIT.with_borrow(|audit| {
            if !audit.prefix.with_extension("words").exists() {
                assert!(audit.retained.is_empty(), "refused block wrote {} retained bytes for {}",
                        audit.retained.len(), path.display());
            }
        });
        // This independent reference is read only after construction and emission.
        let reference = fs::read(path.with_extension("block")).unwrap();
        assert!(decoded == reference[4..], "output mismatch for {}", path.display());
    }
}
