// Test exports only. Map by top ordinal, then check the induced
// permutation on both sides and *every* active payload.
#[track_caller]
fn local_check(old: &[u32], count: u32, new: &[u32], span: u32, limit: usize) {
    assert!(count > 0 && count <= span && span <= 65536);
    let (old, _) = old[..4 * count as usize].as_chunks::<4>();
    let (new, _) = new[..4 * span as usize].as_chunks::<4>();
    for slot in new {
        assert!(((slot[3] & FLAT_MASK) as usize) <= limit);
        for &links in &slot[..2] {
            assert!(links >> 16 < span && links & 65535 < span);
        }
    }
    let mut rename = vec![u32::MAX; old.len()];
    let mut seen = vec![false; new.len()];
    let (mut x, mut y) = (0usize, 0usize);
    for _ in 0..count {
        assert_eq!(rename[x], u32::MAX);
        assert!(!seen[y]);
        rename[x] = y as u32;
        seen[y] = true;
        assert_eq!(&old[x][2..], &new[y][2..]);
        x = (old[x][0] >> 16) as usize;
        y = (new[y][0] >> 16) as usize;
    }
    assert_eq!((x, y), (0, 0));
    assert_eq!(rename[0], 0);
    for (id, slot) in old.iter().enumerate() {
        for j in 0..2 {
            let link = slot[j];
            let expected = rename[(link & 65535) as usize] | (rename[(link >> 16) as usize] << 16);
            assert_eq!(new[rename[id] as usize][j], expected, "node {id} side {j}");
        }
    }
    for (id, &live) in seen.iter().enumerate() {
        if !live {
            assert_eq!(new[id], [0; 4]);
        }
    }
}
