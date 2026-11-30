use permutation_compression::{Error, Family, Validated};

fn verify(rows: &[u32]) {
    let valid = Validated::new(rows).unwrap();
    let mut maps = vec![
        valid.adaptive(),
        valid.build(Family::Array).unwrap(),
        valid.build(Family::Packed).unwrap(),
    ];
    if let Ok(m) = valid.build(Family::Blocks) {
        maps.push(m);
    }
    for m in maps {
        for (x, &y) in rows.iter().enumerate() {
            assert_eq!(m.query(x, false), Some(y));
            assert_eq!(m.query(y as usize, true), Some(x as u32));
        }
        assert_eq!(m.query(rows.len(), true), None);
    }
}
fn permutations(a: &mut [u32], i: usize) {
    if i == a.len() {
        verify(a);
        return;
    }
    for j in i..a.len() {
        a.swap(i, j);
        permutations(a, i + 1);
        a.swap(i, j);
    }
}
#[test]
fn exhaustive() {
    for n in 0..=8 {
        permutations(&mut (0..n).collect::<Vec<_>>(), 0);
    }
}
#[test]
fn boundaries_and_multicycle() {
    for n in [1, 63, 64, 65, 2047, 2048, 2049, 65536, 65537] {
        let mut rows: Vec<_> = (0..n).map(|i| (i + 64) % n).collect();
        verify(&rows);
        if n > 1 {
            rows.swap(n as usize - 1, n as usize - 2);
            verify(&rows);
        }
    }
    for bad in [&[0, 0][..], &[2, 0], &[u32::MAX]] {
        assert!(matches!(
            Validated::new(bad),
            Err(Error::InvalidPermutation)
        ));
    }
}
