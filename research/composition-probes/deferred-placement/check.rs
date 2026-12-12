#![forbid(unsafe_code)]
#[path = "../island-loans-i9/cursor.rs"]
mod cursor;
mod fold;
#[path = "../island-loans-i9/lap.rs"]
mod lap;
mod layout;
#[path = "../island-loans-i9/tape.rs"]
mod tape;
use fold::Fold;
use mibz2::{crc, Kernels};
use std::cell::Cell;

fn reference(x: &[u8]) -> u64 {
    let mut sum = 0u64;
    for w in x.chunks(8) {
        let value = if w.len() == 8 {
            u64::from_le_bytes(w.try_into().unwrap())
        } else {
            w.iter().map(|&x| u64::from(x)).sum()
        };
        sum = sum.wrapping_add(value);
    }
    sum
}

fn main() {
    let mut args = std::env::args().skip(1);
    let input = std::fs::read(args.next().unwrap()).unwrap();
    let refs = [0, 1].map(|_| std::fs::read(args.next().unwrap()).unwrap());
    assert!(args.next().is_none());
    let choices = layout::selections();
    let k = Kernels::detect();
    let mut id = 0;
    let mut base = 0;
    let mut folds = [0u64; 2];
    let mut pieces = 0;
    let mut moved = 0;
    let mut reloc = 0;
    let mut naive_wrong = [0; 2];
    let mut crossing = [0; 2];
    let mut adjacent = [0; 2];
    let mut shifted = 0;
    let mut distinct_words = 0;
    let mut total_stops = 0;
    let mut program = [0; 3];
    let mut order_bytes = 0;
    let mut identity = 0;
    let mut wrong_seam = 0;
    let mut tiny = 0;
    let mut largest = 0;
    let combined = Cell::new(0u32);
    let mut order_changes = 0;
    let mut altered = 0;
    let mut streams = 0;
    lap::scan(
        &input,
        |b| {
            let (l, partition) = layout::Pieces::from(b, &choices[id]);
            let spelling = partition.spelling(&l, b.crc);
            let mut out = Vec::new();
            let mut offsets = Vec::new();
            spelling.render(&mut out, &mut offsets);
            let count = offsets.len() - 1;
            program[0] += spelling.tape.pool.len();
            program[1] += spelling.tape.ops.len() * 4;
            program[2] += spelling.cursor.stops.len() * 8;
            total_stops += spelling.cursor.stops.len();
            let mut addresses = vec![0; count];
            let mut pair = [0; 2];
            let mut seam_lengths = vec![0; count];
            let mut at_row = 0;
            for (i, w) in offsets.windows(2).enumerate() {
                let n = w[1] - w[0];
                seam_lengths[i] = n;
                at_row += n;
                if count > 1 {
                    if n < 8 {
                        tiny += 1;
                    }
                    largest = largest.max(n);
                }
            }
            assert_eq!(at_row, out.len());
            for side in 0..2 {
                let expected = &refs[side][base..base + out.len()];
                let mut pos = 0;
                let mut state = !0;
                let mut f = Fold::default();
                let mut naive = 0u64;
                let mut prev = None;
                for &where_ in &partition.order[side] {
                    let i = where_ as usize;
                    let bytes = &out[offsets[i]..offsets[i + 1]];
                    assert_eq!(seam_lengths[i], bytes.len());
                    if prev == Some(i) {
                        adjacent[side] += 1;
                    }
                    prev = Some(i + 1);
                    if count > 1 {
                        if side == 0 {
                            addresses[i] = pos;
                            if pos == offsets[i] {
                                identity += bytes.len();
                            }
                        } else if addresses[i] != pos {
                            reloc += bytes.len();
                            moved += 1;
                            if (addresses[i] ^ pos) & 7 != 0 {
                                shifted += bytes.len();
                            }
                        }
                        if pos % 8 != 0 {
                            crossing[side] += 1;
                        }
                    }
                    assert!(
                        bytes == &expected[pos..pos + bytes.len()],
                        "wrong bytes block {id} choice {side} at {pos}"
                    );
                    state = crc::update_with(state, bytes, k);
                    f.feed(bytes);
                    naive = naive.wrapping_add(reference(bytes));
                    pos += bytes.len();
                }
                assert_eq!(pos, out.len());
                assert_eq!(!state, b.crc);
                let value = f.finish();
                assert_eq!(value, reference(expected));
                naive_wrong[side] += usize::from(naive != value);
                pair[side] = value;
                folds[side] = folds[side].wrapping_add(value);
            }
            if count > 1 {
                pieces += count;
                order_bytes += count * 2;
                distinct_words += usize::from(pair[0] != pair[1]);
                order_changes += usize::from(partition.order[0] != partition.order[1]);
                let boundary = base + out.len();
                altered += refs[0][base..boundary]
                    .iter()
                    .zip(&refs[1][base..boundary])
                    .filter(|(x, y)| x != y)
                    .count();
                wrong_seam += usize::from(
                    spelling.cursor.stops.len() != cursor::Cursor::classify(&l.bytes).len(),
                );
            }
            combined.set(combined.get().rotate_left(1) ^ b.crc);
            base += out.len();
            id += 1;
        },
        |end| {
            assert_eq!(combined.replace(0), end);
            streams += 1;
        },
    );
    assert_eq!(
        (id, base, pieces, reloc, altered, order_changes, wrong_seam),
        (431, 209700196, 12068, 186263580, 177426234, 233, 0)
    );
    assert!(refs.iter().all(|r| r.len() == base));
    assert_eq!(folds[0].wrapping_mul(4), 2207528678264994632);
    assert_eq!(combined.get(), 0);
    println!(
        "blocks={id} streams={streams} bytes={base} choices={order_changes} altered={altered}"
    );
    println!("pieces={pieces} tiny={tiny} largest={largest} moved={moved} relocated_bytes={reloc} changed_phase_bytes={shifted}");
    println!("identity_bytes={identity} adjacent={adjacent:?} crossing={crossing:?} naive_wrong={naive_wrong:?} distinct_folds={distinct_words}");
    println!(
        "folds={folds:?} counts={total_stops} order_bytes={order_bytes} program_bytes={program:?}"
    );
}
