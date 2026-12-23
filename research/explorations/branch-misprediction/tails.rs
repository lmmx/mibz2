pub fn tails(records: &[u16], n: u32, p: u32, evac: Option<usize>) {
    // SWEEP_REFERENCE
    // Inserted inside the cost-map sweep helper, after its independent edge count.
    k.rle_meta.enabled = false;
    let mut weighted = vec![0usize; dict_entries];
    let mut prev = 0;
    for band in &k.bands {
        weighted[band.code() as usize] += (band.end() - prev) as usize;
        prev = band.end();
    }
    assert_eq!(weighted, emitted_cnt);
    let count = |cut| {
        (0..dict_entries)
            .filter(|&c| word_len[c] > cut)
            .map(|c| weighted[c])
            .sum::<usize>()
    };
    let trips = (0..dict_entries)
        .map(|c| word_len[c].saturating_sub(1) / 64 * weighted[c])
        .sum::<usize>();
    let h16 = (0..dict_entries)
        .map(|c| word_len[c].saturating_sub(16) * weighted[c])
        .sum::<usize>();
    let (e, long, searches, fragments) = thick_front(records, p);
    assert_eq!((e, long), (count(1), count(16)));
    print!(
        "\t{m}\t{}\t{}\t{e}\t{h16}\t{long}\t{}\t{}\t{}\t{}\t{trips}\t{searches}\t{fragments}",
        stats.thick,
        k.bands.len(),
        count(32),
        count(64),
        count(128),
        count(256)
    );
    if let Some(evac) = evac {
        // Replay the historical counter's omitted checked suffix branch. This
        // oracle consumes the recorded evacuation point and is not a predictor.
        let mut row = mark;
        let mask = (1 << bits) - 1;
        let mut suffix = Vec::new();
        let mut left = 0;
        for i in 0..m {
            let edge = k.edges[row as usize];
            if i >= m - evac {
                let len = word_len[(edge >> bits) as usize];
                suffix.push(len);
                left += len;
            }
            row = edge & mask;
            assert_eq!(row == mark, i + 1 == m);
        }
        let mut missed = 0;
        for chunk in suffix.chunks(256) {
            let mut checked = false;
            let guarded = chunk.len() * INLINE <= left;
            for (i, &len) in chunk.iter().enumerate() {
                left -= len;
                if len > INLINE {
                    missed += usize::from(checked);
                    checked |= guarded && (chunk.len() - i - 1) * INLINE > left;
                }
            }
        }
        print!("\t{missed}");
    } else {
        print!("\t-");
    }
    if let Some(bytes) = interval_rle::edited_length(&mut k, n as usize, m, mark, bits) {
        let mut edited = [0usize; 5];
        let mut mass = 0;
        for &edge in &k.edges[..m] {
            let c = (edge >> bits) as usize;
            let len = if k.lens[c] == LONG {
                long_word(&k.inline16[c], &k.spelling).len()
            } else {
                k.lens[c] as usize
            };
            mass += len;
            for (i, v) in edited.iter_mut().enumerate() {
                *v += usize::from(len > (16 << i));
            }
        }
        assert_eq!(mass, bytes);
        // The exact increment is one signed correction per changed row.
        let mut corrected = [count(16), count(32), count(64), count(128), count(256)];
        for &(row, old) in &k.rle_meta.revert {
            let before = word_len[(old >> bits) as usize];
            let new = (k.edges[row] >> bits) as usize;
            let after = if k.lens[new] == LONG {
                long_word(&k.inline16[new], &k.spelling).len()
            } else {
                k.lens[new] as usize
            };
            for (i, value) in corrected.iter_mut().enumerate() {
                *value = *value - usize::from(before > (16 << i)) + usize::from(after > (16 << i));
            }
        }
        assert_eq!(edited, corrected);
        print!("\t{}", k.rle_meta.revert.len());
        print!("\t{bytes}");
        for v in edited {
            print!("\t{v}");
        }
    }
    println!();
}

// Follow the disjoint thick interiors from their entrances only.
// At depth d, intervals are exactly the d-th thick rows of returns longer than d.
fn thick_front(records: &[u16], p: u32) -> (usize, usize, usize, usize) {
    let mut next = [0u32; 256];
    maximal(records, |c, _, w| next[c as usize] += w);
    let mut n = 0;
    for x in &mut next {
        let w = *x;
        *x = n;
        n += w;
    }
    let mut thick = Vec::new();
    let mut frontier = Vec::new();
    each_run(records, p, LIMIT, |c, a, w, thin| {
        let f = &mut next[c as usize];
        if !thin {
            thick.push((a, a + w, *f));
        }
        *f += w;
    });
    // Complement of LF(thick) consists of LF(thin), at most strips + 1 intervals.
    let mut images: Vec<_> = thick.iter().map(|&(a, b, f)| (f, f + b - a)).collect();
    images.sort_unstable();
    let mut last = 0;
    for (a, b) in images.into_iter().chain([(n, n)]) {
        if last < a {
            frontier.push((last, a));
        }
        last = b;
    }
    let (mut e, mut long, mut searches, mut fragments) = (0, 0, 0, 0);
    let mut scratch = Vec::new();
    for depth in 1..=16 {
        scratch.clear();
        for &(lo, hi) in &frontier {
            searches += 1;
            let i = thick.partition_point(|&(_, b, _)| b <= lo);
            for &(a, b, f) in &thick[i..] {
                if a >= hi {
                    break;
                }
                let l = a.max(lo);
                let r = b.min(hi);
                fragments += 1;
                if depth == 1 {
                    e += (r - l) as usize;
                }
                if depth == 16 {
                    long += (r - l) as usize;
                } else {
                    scratch.push((f + l - a, f + r - a));
                }
            }
        }
        std::mem::swap(&mut scratch, &mut frontier);
    }
    (e, long, searches, fragments)
}
