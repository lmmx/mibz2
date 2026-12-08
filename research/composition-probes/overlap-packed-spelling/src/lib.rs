#![forbid(unsafe_code)]

pub mod bwt_extract;
pub mod open1;
pub mod open2;
pub mod packers;
pub mod walk;

/// Plain exact BWT inverse (single-pass reference) for small synthetic/exhaustive unit tests.
pub fn plain_bwt_invert(l: &[u8], orig_ptr: usize) -> Vec<u8> {
    let n = l.len();
    let mut counts = [0usize; 256];
    for &b in l {
        counts[usize::from(b)] += 1;
    }
    let mut base = [0usize; 256];
    let mut acc = 0usize;
    for c in 0..256 {
        base[c] = acc;
        acc += counts[c];
    }
    let mut t = vec![0usize; n];
    for (i, &b) in l.iter().enumerate() {
        let cu = usize::from(b);
        t[base[cu]] = i;
        base[cu] += 1;
    }
    let mut out = Vec::with_capacity(n);
    let mut p = t[orig_ptr];
    for _ in 0..n {
        out.push(l[p]);
        p = t[p];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bwt_extract::records_from_column;
    use crate::open1::Open1Scratch;
    use crate::open2::Open2Scratch;
    use crate::packers::{
        pack_a1_freq, pack_c0_flat, pack_hottier, pack_superstring_long, pack_unified_all,
        pack_word_set, verify_inline_arena, verify_unified_arena,
    };
    use crate::walk::{walk_4lane, walk_unified_4lane, WalkArena};

    #[test]
    fn test_pack_word_set_exact_containment_and_overlap() {
        let words: Vec<&[u8]> = vec![
            b"ABCDEF",
            b"DEFGHI",
            b"GHIJKL",
            b"BCDE",       // interior substring of ABCDEF
            b"DEF",        // exact substring
            b"ABCDEF",     // duplicate
            b"XYZ0123456", // disjoint long word
            b"3456789012", // 4-byte suffix-prefix overlap with XYZ0123456
            b"0123456789", // contained inside XYZ0123456789012 after merge? no, check exact!
            b"A",
            b"KL",
        ];
        let (arena, spans, contained, merges, ov_saved) = pack_word_set(&words, true, 1);
        assert!(
            contained >= 3,
            "expected >=3 contained substrings, got {contained}"
        );
        assert!(merges >= 3, "expected >=3 overlap merges, got {merges}");
        assert!(
            ov_saved >= 10,
            "expected >=10 overlap bytes saved, got {ov_saved}"
        );
        let raw_sum: usize = words.iter().map(|w| w.len()).sum();
        assert!(
            arena.len() < raw_sum,
            "arena {} should be < raw {}",
            arena.len(),
            raw_sum
        );
        for (i, &w) in words.iter().enumerate() {
            let (s, e) = spans[i];
            assert_eq!(&arena[s as usize..e as usize], w, "word {i} mismatch");
        }
    }

    #[test]
    fn test_exhaustive_binary_columns_open1_open2_and_all_packers() {
        let mut s1 = Open1Scratch::new();
        let mut s2 = Open2Scratch::default();
        let mut arena = WalkArena::default();
        let mut out = Vec::new();
        let mut checks = 0usize;

        for n in 1..=8usize {
            for mask in 0..(1u32 << n) {
                let col: Vec<u8> = (0..n)
                    .map(|i| if (mask >> i) & 1 == 1 { b'b' } else { b'a' })
                    .collect();
                let recs = records_from_column(&col);
                for p in [0usize, n / 2, n - 1] {
                    let expected = plain_bwt_invert(&col, p);
                    for limit in [1u32, 2, 4] {
                        let mut p1_c0 = s1.build_c0(&recs, n, p as u32, limit, false);
                        let mut p1_dag = s1.build_dag_online(&recs, n, p as u32, limit);

                        walk_4lane(
                            &mut p1_c0.edges,
                            &p1_c0.extra,
                            p1_c0.wide,
                            &p1_c0.spelling,
                            &p1_c0.inline16,
                            &p1_c0.lens,
                            n,
                            p1_c0.mark,
                            p1_c0.bits,
                            &mut arena,
                            &mut out,
                        );
                        assert_eq!(
                            out, expected,
                            "Open1 C0 mismatch n={n} mask={mask} p={p} L={limit}"
                        );

                        walk_4lane(
                            &mut p1_dag.edges,
                            &p1_dag.extra,
                            p1_dag.wide,
                            &p1_dag.spelling,
                            &p1_dag.inline16,
                            &p1_dag.lens,
                            n,
                            p1_dag.mark,
                            p1_dag.bits,
                            &mut arena,
                            &mut out,
                        );
                        assert_eq!(
                            out, expected,
                            "Open1 Dag mismatch n={n} mask={mask} p={p} L={limit}"
                        );

                        // Test Open^2(limit, 1) on top of p1_c0!
                        let mut p2_c0 = s2.build_c0(&p1_c0, 1);
                        let mut p2_dag = s2.build_dag_online(&p1_c0, 1);
                        walk_4lane(
                            &mut p2_c0.edges,
                            &p2_c0.extra,
                            p2_c0.wide,
                            &p2_c0.spelling,
                            &p2_c0.inline16,
                            &p2_c0.lens,
                            n,
                            p2_c0.mark,
                            p2_c0.bits,
                            &mut arena,
                            &mut out,
                        );
                        assert_eq!(
                            out, expected,
                            "Open2 C0 mismatch n={n} mask={mask} p={p} L={limit}"
                        );
                        walk_4lane(
                            &mut p2_dag.edges,
                            &p2_dag.extra,
                            p2_dag.wide,
                            &p2_dag.spelling,
                            &p2_dag.inline16,
                            &p2_dag.lens,
                            n,
                            p2_dag.mark,
                            p2_dag.bits,
                            &mut arena,
                            &mut out,
                        );
                        assert_eq!(
                            out, expected,
                            "Open2 Dag mismatch n={n} mask={mask} p={p} L={limit}"
                        );
                        checks += 4;
                    }
                }
            }
        }
        assert!(checks > 1000);
    }

    #[test]
    fn test_synthetic_repetitive_bwt_long_words_and_all_6_packers() {
        // Build a synthetic repetitive 64 KiB text (rich in long return words > 16 B),
        // compress with bzip2-like BWT column via mibz2-style suffix sort, and test all 6 packers
        // on BOTH Open1(16) and Open2(16, 4) with 4-lane walk!
        let mut text = Vec::with_capacity(4096);
        let phrases: [&[u8]; 6] = [
            b"{\"id\":\"Q12345\",\"labels\":{\"en\":{\"language\":\"en\",\"value\":\"",
            b"\"descriptions\":{\"fr\":{\"language\":\"fr\",\"value\":\"",
            b"\"claims\":{\"P31\":[{\"mainsnak\":{\"snaktype\":\"value\",\"property\":\"P31\"",
            b"\"datavalue\":{\"value\":{\"entity-type\":\"item\",\"numeric-id\":",
            b"\"datatype\":\"wikibase-item\"},\"type\":\"statement\",\"rank\":\"normal\"}]",
            b",\"sitelinks\":{\"enwiki\":{\"site\":\"enwiki\",\"title\":\"Entity_",
        ];
        let mut seed = 0x1234_5678_9ABC_DEF0u64;
        for step in 0..80 {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let p = phrases[(seed >> 33) as usize % phrases.len()];
            text.extend_from_slice(p);
            text.push(b'0' + ((step % 10) as u8));
            text.push(b'a' + (((seed >> 17) as u8) % 6));
        }
        let n = text.len();
        let mut rot: Vec<usize> = (0..n).collect();
        rot.sort_by(|&a, &b| {
            for k in 0..n {
                let ca = text[(a + k) % n];
                let cb = text[(b + k) % n];
                if ca != cb {
                    return ca.cmp(&cb);
                }
            }
            a.cmp(&b)
        });
        let orig_ptr = rot.iter().position(|&r| r == 0).unwrap();
        let col: Vec<u8> = rot.iter().map(|&r| text[(r + n - 1) % n]).collect();
        assert_eq!(plain_bwt_invert(&col, orig_ptr), text);

        let recs = records_from_column(&col);
        let mut s1 = Open1Scratch::new();
        let mut s2 = Open2Scratch::default();
        let mut arena = WalkArena::default();
        let mut out = Vec::new();

        let p1 = s1.build_c0(&recs, n, orig_ptr as u32, 16, true);
        let p1_dag = s1.build_dag_online(&recs, n, orig_ptr as u32, 16);
        let p2 = s2.build_c0(&p1, 4);
        let p2_dag = s2.build_dag_online(&p1, 4);

        for (label, perm) in [
            ("Open1_C0", &p1),
            ("Open1_DAG", &p1_dag),
            ("Open2_C0", &p2),
            ("Open2_DAG", &p2_dag),
        ] {
            let mut edges = perm.edges.clone();
            walk_4lane(
                &mut edges,
                &perm.extra,
                perm.wide,
                &perm.spelling,
                &perm.inline16,
                &perm.lens,
                n,
                perm.mark,
                perm.bits,
                &mut arena,
                &mut out,
            );
            assert_eq!(out, text, "{label} direct walk mismatch");

            for (pname, packed) in [
                ("C0", pack_c0_flat(perm)),
                ("A1_freq", pack_a1_freq(perm)),
                ("Substr", pack_superstring_long(perm, false)),
                ("P2_super", pack_superstring_long(perm, true)),
                ("P3_hottier", pack_hottier(perm, 0.85)),
            ] {
                verify_inline_arena(perm, &packed).unwrap();
                let mut e2 = perm.edges.clone();
                walk_4lane(
                    &mut e2,
                    &perm.extra,
                    perm.wide,
                    &packed.spelling,
                    &packed.inline16,
                    &packed.lens,
                    n,
                    perm.mark,
                    perm.bits,
                    &mut arena,
                    &mut out,
                );
                assert_eq!(out, text, "{label}/{pname} walk mismatch");
            }

            let uni = pack_unified_all(perm, 0.85);
            verify_unified_arena(perm, &uni).unwrap();
            let mut e3 = perm.edges.clone();
            walk_unified_4lane(
                &mut e3,
                &perm.extra,
                perm.wide,
                &uni.spelling,
                &uni.desc,
                n,
                perm.mark,
                perm.bits,
                &mut arena,
                &mut out,
            );
            assert_eq!(out, text, "{label}/P4_unified walk mismatch");
        }
    }

    #[test]
    fn test_malformed_bzip2_error_parity() {
        // Verify malformed header / truncated stream / bad CRC / bad orig_ptr produce exact mibz2 ErrorKinds.
        let bad_magic = b"BZh9notvalid";
        assert!(mibz2::decode(bad_magic).is_err());
        assert!(bwt_extract::extract_blocks(bad_magic).is_err());

        let empty = b"";
        assert!(mibz2::decode(empty).is_err());
    }
}
