#[cfg(test)]
mod projected_tests {
    use super::*;

    #[test]
    fn every_plane_position_and_ordinal() {
        for c in 0u16..4096 {
            for k in 0..QUANTUM {
                let mut words = [0u16; QUANTUM];
                words[k] = c;
                let mut dst = [0xff; 48];
                project_quantum(&mut dst, &words);
                let off = k / 16 * 24;
                let shift = k % 16 * 4;
                assert_eq!(dst[off + k % 16], c as u8);
                assert_eq!(
                    u64::from_le_bytes(dst[off + 16..off + 24].try_into().unwrap()),
                    u64::from(c >> 8) << shift
                );
            }
        }
    }

    #[test]
    fn raw_and_evacuated_pages_match_for_every_tail() {
        let mut book = vec![0u8; 131072];
        for i in 0..3840usize {
            let p = 16384 + 2 * i;
            let extra = 1 + i % 68;
            let descriptor = (extra << 16) | p / 2;
            book[4 * i..4 * i + 4].copy_from_slice(&(descriptor as u32).to_le_bytes());
        }
        for i in 16384..book.len() {
            book[i] = (i * 127) as u8;
        }
        for n in 1..=PAGE_CODES {
            let mut page = [0u8; PROJECTED_PAGE];
            let mut expected = vec![];
            for g in 0..n.div_ceil(QUANTUM) {
                let mut group = [0xffffu16; QUANTUM];
                for (j, code) in group.iter_mut().enumerate() {
                    let i = g * QUANTUM + j;
                    if i == n {
                        break;
                    }
                    if (i ^ n) % 7 < 3 {
                        *code = (i ^ n) as u8 as u16;
                        expected.push(*code as u8);
                    } else {
                        let id = (31 * i + 93 * n) % 3840;
                        *code = (256 + id) as u16;
                        let p = 16384 + 2 * id;
                        expected.extend_from_slice(&book[p..p + 2 + id % 68]);
                    }
                }
                project_quantum(&mut page[48 * g..48 * g + 48], &group);
            }
            let words: Vec<_> = page
                .chunks_exact(4)
                .map(|a| u32::from_le_bytes(a.try_into().unwrap()))
                .collect();
            let size = expected.len();
            let mut out = vec![0xff; size + INLINE];
            assert_eq!(
                expand::<false>(&mut out[..size - 1], 0, &book, &page, &[], n),
                None
            );
            assert_eq!(
                expand::<true>(&mut out, 0, &book, &[], &words, n),
                Some(size)
            );
            assert_eq!(out[..size], expected);
            out.fill(0xff);
            assert_eq!(
                expand::<false>(&mut out, 0, &book, &page, &[], n),
                Some(size)
            );
            assert_eq!(out[..size], expected);
        }
    }
}
