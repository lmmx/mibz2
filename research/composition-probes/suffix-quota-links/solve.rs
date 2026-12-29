//! Conditional writer comparison. No link discovery, edit cost, page
//! fault or CRC saving is inferred. Membership is fixed by actual anchors.
#![forbid(unsafe_code)]
use super::{page_start, Program, INLINE, N, PAGE_CODES, U16_PAGE_BYTES};
use crate::{
    open::{long_slot, long_word, LONG},
    Kernels,
};
use std::{
    hint::black_box,
    sync::atomic::{AtomicUsize, Ordering},
    time::Instant,
};
#[path = "book.rs"]
mod book;
#[path = "grammar.rs"]
mod grammar;
static INDEX: AtomicUsize = AtomicUsize::new(0);

fn bytes(p: &Program, c: u16) -> &[u8] {
    let k = c as usize;
    let w = p.widths[k];
    if w == LONG {
        long_word(&p.slots[k], &p.long)
    } else {
        &p.slots[k][..w as usize]
    }
}
fn insert(p: &mut Program, data: &[u8]) -> u16 {
    let index = u16::try_from(p.slots.len()).unwrap();
    if data.len() <= INLINE {
        let mut slot = [0; INLINE];
        slot[..data.len()].copy_from_slice(data);
        p.slots.push(slot);
        p.widths.push(data.len() as u8);
    } else {
        let start = p.long.len();
        p.long.extend_from_slice(data);
        p.slots.push(long_slot(start as u32, p.long.len() as u32));
        p.widths.push(LONG);
    }
    index
}
fn codes(p: &Program, s: &[u8], (first, last, tail): (u16, u16, u16)) -> Vec<u16> {
    let mut dest = vec![];
    let mut i = first;
    loop {
        let n = if i == last { tail as usize } else { PAGE_CODES };
        let start = page_start(s.len(), i, U16_PAGE_BYTES);
        dest.extend(
            s[start..start + 2 * n]
                .chunks_exact(2)
                .map(|a| u16::from_le_bytes([a[0], a[1]])),
        );
        if i == last {
            return dest;
        }
        i = p.arena.next_page[i as usize];
    }
}
/// The original chain of page IDs is kept, dropping only surplus tails.
fn pack(p: &mut Program, s: &mut [u8], first: u16, values: &[u16]) {
    let mut last = first;
    let mut used = 0;
    for (k, chunk) in values.chunks(PAGE_CODES).enumerate() {
        if k > 0 {
            last = p.arena.next_page[last as usize]
        }
        let start = page_start(s.len(), last, U16_PAGE_BYTES);
        for (i, &c) in chunk.iter().enumerate() {
            s[start + 2 * i..start + 2 * i + 2].copy_from_slice(&c.to_le_bytes());
            p.len += bytes(p, c).len();
        }
        used = chunk.len();
    }
    if used > 0 {
        p.segments.push((first, last, used as u16))
    }
}

/// Identical production page loop on every arm. The CRC check is in
/// finish, outside this bracket. An incorrect final length aborts.
#[inline(never)]
fn emit(p: &Program, s: &[u8], dst: &mut [u8], k: Kernels) {
    let mut d = 0;
    assert_eq!(p.len, dst.len());
    for &(first, last, tail) in &p.segments {
        let mut i = first;
        loop {
            let n = if i == last { tail as usize } else { PAGE_CODES };
            let at = page_start(s.len(), i, U16_PAGE_BYTES);
            let page = &s[at..at + 2 * n];
            d += super::super::spell_program_page(
                page,
                &mut dst[d..],
                &p.slots,
                &p.widths,
                &p.long,
                k.avx2,
            )
            .unwrap();
            if i == last {
                break;
            }
            i = p.arena.next_page[i as usize];
        }
    }
    assert_eq!(d, p.len);
}

fn empty(p: &Program) -> Program {
    let mut z = Program::default();
    z.arena.next_page.clone_from(&p.arena.next_page);
    z.long.clone_from(&p.long);
    z
}
pub(super) fn measure(p: &Program, s: &[u8], old: &[u32], bits: u32, root: u32, dict: usize) {
    let index = INDEX.fetch_add(1, Ordering::Relaxed);
    let k = Kernels::detect();
    assert!(k.avx2);
    let m = old.len();
    let mask = (1 << bits) - 1;
    let mut pins = vec![false; m];
    for i in 0..N {
        pins[(root as usize + i * m / N) % m] = true;
    }
    let mut stream = Vec::with_capacity(m + N);
    let mut x = root as usize;
    for _ in 0..m {
        if pins[x] {
            stream.push(257u16)
        }
        stream.push((old[x] >> bits).min(256) as u16);
        x = (old[x] & mask) as usize;
    }
    assert_eq!(x, root as usize);
    assert_eq!(p.segments.len(), N);
    let b = book::Book::load(grammar::decode(book::SPECS.lines().next().unwrap()));
    let answer = b.reference(old, bits, dict, &pins, root, &stream);
    let (mut q, mut short) = (empty(p), empty(p));
    let (mut qs, mut ss) = (vec![0; s.len()], vec![0; s.len()]);
    short.widths.clone_from(&p.widths);
    short.slots.clone_from(&p.slots);
    q.slots.extend_from_slice(&p.slots[..256]);
    q.widths.extend_from_slice(&p.widths[..256]);
    for word in &b.words {
        let w = word.iter().map(|&v| v as u8).collect::<Vec<_>>();
        insert(&mut q, &w);
    }
    q.slots.extend_from_slice(&p.slots[256..]);
    q.widths.extend_from_slice(&p.widths[256..]);
    let (mut short_count, mut issued, mut edits, mut changed, mut walked) = (0, 0, 0, 0, 0);
    for &seg in &p.segments {
        assert!(pins[x]);
        let seq = codes(p, s, seg);
        let sh = seq
            .iter()
            .copied()
            .filter(|&w| p.widths[w as usize] != LONG)
            .collect::<Vec<_>>();
        short_count += sh.len();
        pack(&mut short, &mut ss, seg.0, &sh);
        let mut out = vec![];
        let mut pos = 0;
        while pos < seq.len() {
            let val = answer.edge[x];
            let code = (val >> bits) as usize;
            let active = (256..256 + b.slots as usize).contains(&code);
            let len = if active { b.words[code - 256].len() } else { 1 };
            let mut edit = false;
            let slice = &seq[pos..pos + len];
            for (j, &c) in slice.iter().enumerate() {
                assert_eq!(pins[x], pos + j == 0);
                if old[x] >> bits != u32::from(c) {
                    edit = true;
                    changed += 1;
                }
                x = (old[x] & mask) as usize;
                walked += 1;
            }
            assert_eq!(x, (val & mask) as usize);
            let mut v = code as u16;
            if edit {
                if len == 1 {
                    v = if slice[0] >= 256 {
                        slice[0].checked_add(b.slots as u16).unwrap()
                    } else {
                        slice[0]
                    };
                } else {
                    edits += 1;
                    if std::env::var_os("QUOTA_POSITIONS").is_some() {
                        // Every source of a merged word was an identity code.
                        // A replacement slot can therefore only be an edit.
                        for (j, &w) in slice.iter().enumerate() {
                            if w >= 256 {
                                assert!(w as usize >= dict);
                                eprintln!("at {j} {len}");
                            }
                        }
                    }
                    let data = slice
                        .iter()
                        .flat_map(|&c| bytes(p, c).iter().copied())
                        .collect::<Vec<_>>();
                    v = insert(&mut q, &data);
                }
            }
            assert!(bytes(&q, v)
                .iter()
                .copied()
                .eq(slice.iter().flat_map(|&c| bytes(p, c).iter().copied())));
            out.push(v);
            pos += len;
        }
        assert!(out.len() <= seq.len());
        issued += out.len();
        pack(&mut q, &mut qs, seg.0, &out);
    }
    assert_eq!((walked, x, issued + answer.bill.cut), (m, root as usize, m));
    assert!(q.widths.len() <= (u32::MAX >> bits) as usize);
    let mut dense = empty(&q);
    let mut ds = vec![0; s.len()];
    let mut freq = vec![0usize; q.widths.len()];
    for &seg in &q.segments {
        for v in codes(&q, &qs, seg) {
            freq[v as usize] += 1
        }
    }
    let mut keys = (0..freq.len()).filter(|&i| freq[i] > 0).collect::<Vec<_>>();
    keys.sort_unstable_by_key(|&i| (std::cmp::Reverse(freq[i]), i));
    let mut map = vec![u16::MAX; q.widths.len()];
    for (j, &i) in keys.iter().enumerate() {
        dense.slots.push(q.slots[i]);
        dense.widths.push(q.widths[i]);
        map[i] = j as u16;
    }
    for &seg in &q.segments {
        let mut v = codes(&q, &qs, seg);
        for c in &mut v {
            *c = map[*c as usize]
        }
        pack(&mut dense, &mut ds, seg.0, &v);
    }
    assert_eq!((p.len, p.len), (q.len, dense.len));
    let arms = [(p, s), (&q, &qs[..]), (&dense, &ds[..]), (&short, &ss[..])];
    let mut gold = vec![0; p.len];
    let crc = p.finish(s, &mut gold, k).unwrap();
    let mut dst = vec![0; p.len];
    let mut filtered = Vec::with_capacity(short.len);
    for &seg in &short.segments {
        for v in codes(&short, &ss, seg) {
            filtered.extend_from_slice(bytes(&short, v));
        }
    }
    let expected = [&gold, &gold, &gold, &filtered];
    for (i, (a, tape)) in arms.into_iter().enumerate() {
        if i < 3 {
            dst.fill(0xa5);
            assert_eq!(a.finish(tape, &mut dst, k), Some(crc));
            assert!(dst == gold);
        }
        dst.fill(0xcc);
        emit(a, tape, &mut dst[..a.len], k);
        assert!(dst[..a.len] == expected[i][..]);
    }
    let mut row = vec![
        index,
        m,
        answer.bill.cut,
        issued,
        short_count,
        p.len,
        short.len,
        p.widths.len(),
        q.widths.len(),
        dense.widths.len(),
        changed,
        edits,
    ];
    if std::env::var_os("QUOTA_CHECK").is_none() {
        for round in 0..=12 {
            let mut times = [0; 4];
            for j in 0..4 {
                let i = (index + round + j) % 4;
                let (a, tape) = arms[i];
                let output = &mut dst[..a.len];
                let now = Instant::now();
                for _ in 0..3 {
                    emit(black_box(a), black_box(tape), black_box(&mut *output), k);
                    black_box(&*output);
                }
                times[i] = now.elapsed().as_nanos() as usize;
                if round == 0 || round == 12 {
                    assert!(output == expected[i].as_slice())
                }
            }
            if round > 0 {
                row.extend(times);
            }
        }
    }
    println!(
        "{}",
        row.iter()
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join(" ")
    );
}
