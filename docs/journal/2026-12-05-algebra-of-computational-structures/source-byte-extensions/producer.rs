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
        // This independent reference is read only after construction and emission.
        let reference = fs::read(path.with_extension("block")).unwrap();
        assert!(decoded == reference[4..], "output mismatch for {}", path.display());
    }
}
