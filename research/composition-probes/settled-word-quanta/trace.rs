// Safe observer appended to program.rs. Reconstruct the committed byte
// ranges from the FINAL dictionary, including zero-width codes. Never feed
// this trace to a decoder. It serves the paper oracle and checkers only.
impl Program {
    pub(crate) fn trace(
        &self,
        scratch: &[u8],
        dst: &[u8],
        row: &mut crate::sq::Row,
        file: std::path::PathBuf,
    ) {
        use std::io::Write;
        let mut w = std::io::BufWriter::new(std::fs::File::create(file).unwrap());
        let mut word = |value: usize| {
            w.write_all(&u32::try_from(value).unwrap().to_le_bytes())
                .unwrap()
        };
        let original = row["raw_words"];
        let mut occurrences = vec![0; self.widths.len()];
        let value = |code: usize| {
            let size = self.widths[code];
            if size == super::LONG {
                super::long_word(&self.slots[code], &self.long)
            } else {
                &self.slots[code][..usize::from(size)]
            }
        };
        word(original);
        word(self.widths.len());
        for code in 0..self.widths.len() {
            word(value(code).len());
        }
        let mut cursor = 0;
        let mut tile = 0;
        let mut n = 0;
        let mut groups = 0;
        let mut checked = 0;
        let mut checked_suffix = 0;
        let mut escaped_bytes = 0;
        let mut bytes_long = 0;
        let mut literals = 0;
        let mut longs = 0;
        let mut zeros = 0;
        let mut large = 0;
        let mut edits = 0;
        let mut edited_bytes = 0;
        let mut pages = 0;
        for &(first, last, count) in &self.segments {
            let mut p = first;
            loop {
                let words = if p == last {
                    count as usize
                } else {
                    PAGE_CODES
                };
                let start = page_start(scratch.len(), p, U16_PAGE_BYTES);
                let raw = &scratch[start..start + words * 2];
                word(words);
                pages += 1;
                let mut fast = cursor + words * INLINE <= dst.len();
                for (j, pair) in raw.chunks_exact(2).enumerate() {
                    let code = usize::from(u16::from_le_bytes(pair.try_into().unwrap()));
                    occurrences[code] += 1;
                    let bytes = value(code);
                    let len = bytes.len();
                    let end = cursor + len;
                    assert_eq!(&dst[cursor..end], bytes);
                    literals += usize::from(code < 256);
                    n += 1;
                    if code >= original {
                        edits += 1;
                        edited_bytes += len;
                    }
                    zeros += usize::from(len == 0);
                    checked_suffix += usize::from(!fast);
                    if self.widths[code] == super::LONG {
                        longs += 1;
                        assert!(len > INLINE);
                        large += usize::from(len > 64);
                        if end + (words - j - 1) * INLINE > dst.len() {
                            fast = false;
                        }
                        bytes_long += len;
                        if !fast {
                            checked += 1;
                            escaped_bytes += len;
                        }
                    }
                    cursor = end;
                }
                // The trace uses one u32 word count then that many raw u16 codes.
                for pair in raw.chunks_exact(4) {
                    word(u32::from_le_bytes(pair.try_into().unwrap()) as usize);
                }
                if words % 2 == 1 {
                    word(u16::from_le_bytes(raw[raw.len() - 2..].try_into().unwrap()) as usize);
                }
                if cursor - tile >= TILE {
                    groups += (cursor - tile) / 64;
                    tile = cursor;
                }
                if p == last {
                    break;
                }
                p = self.arena.next_page[usize::from(p)];
            }
        }
        if cursor - tile >= 128 {
            groups += (cursor - tile) / 64;
        }
        assert_eq!(n, row["retained"]);
        assert_eq!(cursor, dst.len());
        assert_eq!(cursor, row["crc_bytes"]);
        assert_eq!(checked, row.get("checked_long").copied().unwrap_or(0));
        assert_eq!(
            checked_suffix,
            row.get("checked_suffix").copied().unwrap_or(0)
        );
        assert_eq!(groups, row["crc_groups"]);
        assert_eq!(row["crc_tail"] + row["crc_steps"] * 64, cursor);
        let mut reached = 0;
        let mut reached_bytes = 0;
        for (code, &uses) in occurrences.iter().enumerate() {
            if uses > 0 && self.widths[code] == super::LONG {
                reached += 1;
                reached_bytes += value(code).len();
            }
        }
        row.extend([
            ("pages", pages),
            ("visits", n),
            ("literals", literals),
            ("long", longs),
            ("long_bytes", bytes_long),
            ("checked_long_bytes", escaped_bytes),
            ("over64", large),
            ("zero", zeros),
            ("edit_visits", edits),
            ("edit_bytes", edited_bytes),
            ("live_long", reached),
            ("live_long_bytes", reached_bytes),
            ("program_bytes", cursor),
            (
                "dict_bytes",
                self.widths.len() * (INLINE + 1) + self.long.len(),
            ),
            ("page_bytes", pages * U16_PAGE_BYTES),
        ]);
        w.flush().unwrap();
    }
}
