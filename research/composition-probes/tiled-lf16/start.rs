#[inline(never)]
pub(crate) fn paged_walk(t: &mut Pages, p: u32, out: &mut Vec<u8>, s: &mut SegScratch) {
    let n = t.words.len();
    assert!((131072..=900_000).contains(&n) && (p as usize) < n);
    if s.bufs.is_empty() {
        s.bufs.push(Vec::new());
    }
    let ribbon = &mut s.bufs[0];
    if ribbon.len() < n + EXTRA {
        ribbon.resize(n + EXTRA, 0);
    }
    s.next.resize(S, 0);
    s.n = 0;
    s.first = 0;

    // Artificial rows grow in the step-major direction. After an
    // anchor encounter at most Q - 1 more reads occur. The last
    // (unread) layer wraps to the first to stay in bounds.
    let stop = n.next_multiple_of(TILE);
    let old = t.base.len();
    t.words.resize(stop, 0);
    t.words.extend(0..EXTRA as u16);
    t.base.extend((0..EXTRA / 128).map(|i| {
        let next = (i * 128 + S) % EXTRA;
        ((stop + next) as u32).wrapping_sub((i * 128) as u32) << 8
    }));
    let anchor = |i: usize| (p as usize + i * n / S) % n;
    let cut = ((n - p as usize) * S).div_ceil(n);
    let mut saved = [0u32; S];
    let mut codes = [0u16; S];
    let mut begin = [0u32; S];
    let mut len = [0u32; S];
    let mut suffix = [0u8; S];
    let mut last_tile = usize::MAX;
    let mut first = 0;
    // The ordered anchors are the original anchors cyclically
    // rotated by cut. Spacing >= 256 gives <= 128 per tile.
    for rank in 0..S {
        let i = (rank + cut) % S;
        let r = anchor(i);
        let tile = r / TILE;
        if tile != last_tile {
            first = rank;
            t.base[tile * PAGES + 511] = ((stop + first - ANCHOR as usize) as u32) << 8;
            last_tile = tile;
        }
        saved[i] = t.read(r as u32);
        codes[i] = std::mem::replace(&mut t.words[r], ANCHOR + (rank - first) as u16);
    }
