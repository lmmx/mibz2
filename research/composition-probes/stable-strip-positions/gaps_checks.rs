// Only on the shadow and property exports. Reconstruct original coordinates
// from both lists independent of the gap matcher or its temporary storage.
#[forbid(unsafe_code)]
pub(super) fn verify_projection(
    a: &[u32],
    old: &[u32],
    n: u32,
    m: u32,
    removed: u32,
) -> (usize, usize, u32) {
    // Return all starts in [0,m+positive) and retain an explicit dead tag.
    fn coords(v: &[u32], total: u32) -> Vec<[u32; 2]> {
        let cells = v.as_chunks::<4>().0;
        assert!(!cells.is_empty() && cells.len() <= 65536);
        let mut axes = vec![[u32::MAX; 2]; cells.len()];
        for &[a, b, _, word] in cells {
            for link in [a, b] {
                assert!((link >> 16) < cells.len() as u32 && (link & 65535) < cells.len() as u32);
            }
            assert!(word == 0 || word == flat_atom(word as u8));
        }
        for col in 0..2 {
            let mut last = 0;
            let mut x = 0;
            loop {
                let next = (cells[last][col] >> 16) as usize;
                assert_eq!((cells[next][col] & 65535) as usize, last);
                if next == 0 {
                    break;
                }
                assert_eq!(axes[next][col], u32::MAX);
                assert!(cells[next][2] > 0);
                axes[next][col] = x;
                x += cells[next][2];
                last = next;
            }
            assert_eq!(x, total);
        }
        assert!(axes.iter().all(|[x, y]| (*x == u32::MAX) == (*y == u32::MAX)));
        axes
    }
    let pre = coords(old, n + m);
    let post = coords(a, n + m - removed);
    let mut to_x = vec![u32::MAX; m as usize];
    let mut to_y = to_x.clone();
    let mut original = Vec::new();
    for (id, &[x, y]) in pre.iter().enumerate().skip(1) {
        let w = old[4 * id + 2];
        let atom = old[4 * id + 3];
        assert!(x != u32::MAX && y != u32::MAX);
        if x < m {
            assert_eq!(atom, 0);
            assert!(y >= m && x + w <= m);
            for i in 0..w {
                to_y[(x + i) as usize] = y - m + i;
            }
        } else if y < m {
            assert_eq!(atom, 0);
            assert!(y + w <= m);
            for i in 0..w {
                to_x[(y + i) as usize] = x - m + i;
            }
        } else {
            assert_ne!(atom, 0);
            original.push((x - m, y - m, w, atom));
        }
    }
    assert!(to_x.iter().chain(&to_y).all(|&v| v < n));
    let mut cut = vec![0u32; n as usize + 1];
    let mut live = 0;
    let mut common = 0;
    let mut longest = 0;
    for (id, &[x, y]) in post.iter().enumerate().skip(1) {
        if x == u32::MAX {
            continue;
        }
        live += 1;
        let w = a[4 * id + 2];
        if x < m && y < m {
            common += 1;
            longest = longest.max(w);
            assert_eq!(a[4 * id + 3], 0);
            assert!(x + w <= m && y + w <= m);
            for i in 0..w {
                let raw = to_x[(y + i) as usize];
                assert_eq!(raw, to_y[(x + i) as usize]);
                let target = &mut cut[raw as usize + 1];
                assert_eq!(*target, 0);
                *target = 1;
            }
        }
    }
    for i in 1..cut.len() {
        cut[i] += cut[i - 1];
    }
    assert_eq!(cut[n as usize], removed);
    let project = |p: u32| p - cut[p as usize];
    let mut actual = Vec::new();
    for (id, &[x, y]) in post.iter().enumerate().skip(1) {
        if x == u32::MAX || (x < m && y < m) {
            continue;
        }
        let w = a[4 * id + 2];
        let atom = a[4 * id + 3];
        if x < m || y < m {
            assert_eq!(atom, 0);
            let (term, pos, map) = if x < m { (x, y - m, &to_y) } else { (y, x - m, &to_x) };
            assert!(term + w <= m);
            for i in 0..w {
                let ord = map[(term + i) as usize];
                assert_eq!(project(ord), pos + i);
                assert_eq!(project(ord + 1), pos + i + 1);
            }
        } else {
            actual.push((x - m, y - m, w, atom));
        }
    }
    for (x, y, w, _) in &mut original {
        assert_eq!(project(*x + *w), project(*x) + *w);
        assert_eq!(project(*y + *w), project(*y) + *w);
        *x = project(*x);
        *y = project(*y);
    }
    original.sort_unstable();
    actual.sort_unstable();
    assert_eq!(original, actual);
    (live, common, longest)
}
