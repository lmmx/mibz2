// Appended to the frozen orders.rs with only the old entry point renamed.
// Drive the independent interval sweep and ownership checks. No measurement.
fn shifted(b: &Block, spread_dates: bool) -> Vec<usize> {
    let mut next = b.edges.iter().copied().peekable();
    let mut t: Vec<usize> = Vec::new();
    let mut known = BTreeMap::new();
    for (j, request) in b.copies.iter().enumerate() {
        let mut level = 1;
        while let Some((pred, user)) = next.next_if(|&(_, user)| user == j) {
            assert!(pred < user);
            level = level.max(1 + t[pred]);
        }
        let w = b.key[j].0;
        assert!(w >= 2);
        let s = 13usize.saturating_sub(w).max(1);
        let origin = b.book.size - request.src - request.n;
        let proposed = if spread_dates {
            1 + (origin / 64) % s
        } else {
            s
        };
        let chosen = level.max(proposed);
        assert!((b.d[j]..=b.d[j].max(s)).contains(&chosen) && chosen <= 11);
        assert_eq!(
            *known.entry((w, request.n, origin)).or_insert(chosen),
            chosen
        );
        t.push(chosen);
    }
    assert_eq!(next.next(), None);
    t
}

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    let compact = fs::read(&args[0]).unwrap();
    let truth = fs::read(&args[1]).unwrap();
    let marked = fs::read_to_string(&args[2]).unwrap();
    let mut cur = &compact[..];
    let mut fields = marked.split_whitespace().map(|v| v.parse().unwrap());
    let blocks: Vec<_> = (0..431)
        .map(|i| load(Book::load(&mut cur, i), i, &mut fields))
        .collect();
    assert!(cur.is_empty() && fields.next().is_none());
    let fixed = fixed_keys(&blocks);
    let mut stats: [[Totals; 3]; 4] = Default::default();
    let mut dates = Vec::new();
    let mut workload = Vec::new();
    let mut depths = [0; 4];
    let mut moved = [0; 4];
    let mut arcs = 0;
    for b in blocks {
        let mut streams: [Vec<u64>; 4] = Default::default();
        let f = b.key.iter().map(|key| fixed[key]).collect();
        let t = shifted(&b, false);
        let r = shifted(&b, true);
        arcs += b.edges.len();
        dates.extend(r.iter().map(|&x| x as u8));
        for (i, clock) in [&b.d, &f, &t, &r].into_iter().enumerate() {
            depths[i] = depths[i].max(clock.iter().max().copied().unwrap_or(0));
            moved[i] += clock.iter().zip(&b.d).filter(|(x, y)| x != y).count();
            let [_, graded] = arrange(&b, clock, &mut stats[i]);
            streams[i] = graded;
        }
        let fresh = b.book.forms().fresh(32);
        workload.push(Item {
            book: b.book,
            fresh,
            streams,
        });
    }
    assert_eq!(depths, [11, 21, 11, 11]);
    assert_eq!((arcs, dates.len()), (2_507_784, 1_962_331));
    let mut buf = vec![0; GUARD + workload.iter().map(|x| x.book.size).max().unwrap()];
    for (i, name) in ["D", "F", "T", "R"].into_iter().enumerate() {
        buf.fill(0x61 + i as u8);
        assert_eq!(
            run(i, &workload, &mut buf, Some(&truth)),
            (truth.len(), 9_775_254_206_421_024_466)
        );
        eprintln!("{name} depth={} moved={}", depths[i], moved[i]);
        for (j, rule) in ["free", "line0", "line32"].into_iter().enumerate() {
            stats[i][j].report(name, rule);
        }
    }
    let beats = |which: usize, percent: usize| {
        (1..=2).all(|i: usize| stats[3][i].upper * 100 < stats[which][i].lower * percent)
    };
    eprintln!("primary R < F {}", beats(1usize, 100usize));
    let earned = (1..=2).all(|i| stats[3][i].upper * 100 <= stats[0][i].lower * 90);
    eprintln!("writer R <= 0.90 D {earned}");
    fs::write(&args[3], dates).unwrap();
}
