// Separate from all price builds. Serialize the edited graph, exact live
// dictionary, order and payload of the actual emitted pages. No uninitialized
// padding, unused page tails or vector capacities are semantic.
impl Program {
    fn witness(&self, links: &[u32], scratch: &[u8], root: u32, bits: u32) {
        let mut b = Vec::new();
        macro_rules! w {
            ($v:expr) => {
                b.extend_from_slice(&($v as u32).to_le_bytes())
            };
        }
        for v in [
            links.len(),
            root as usize,
            bits as usize,
            self.len,
            self.widths.len(),
        ] {
            w!(v);
        }
        for &v in links {
            w!(v);
        }
        for (&l, s) in self.widths.iter().zip(&self.slots) {
            let word = if l == super::super::LONG {
                super::super::long_word(s, &self.long)
            } else {
                &s[..l as usize]
            };
            w!(word.len());
            b.extend_from_slice(word);
        }
        w!(self.segments.len());
        let mut total = 0;
        for &(head, tail, last) in &self.segments {
            let mut p = head;
            loop {
                let count = if p == tail { last as usize } else { PAGE_CODES };
                w!(p);
                w!(count);
                let start = page_start(scratch.len(), p, U16_PAGE_BYTES);
                b.extend_from_slice(&scratch[start..start + count * 2]);
                total += count;
                assert!(total <= links.len());
                if p == tail {
                    break;
                }
                p = self.arena.next_page[p as usize];
            }
            w!(NONE_PAGE);
        }
        assert_eq!(total, links.len());
        use std::io::Write;
        std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(std::env::var("FINAL").unwrap())
            .unwrap()
            .write_all(&b)
            .unwrap();
    }
}
