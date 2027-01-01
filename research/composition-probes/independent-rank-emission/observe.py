"""Untimed E1 counters plus a portable post-edit specimen for kernel experiments."""
from pathlib import Path
import sys

t = Path(sys.argv[1]) / "src" / "open"
p = t.with_suffix(".rs")
s = p.read_text()
i = s.index("        if out_tail_tour::Arena::can_direct_into", s.index("fn try_program_ranks_slice"))
s = s[:i]+'''        eprintln!("edit {root} {m} {bits} {end} {} {}", queues_buf.len(), stats.bands);
        if let Some(folder) = std::env::var_os("DUMP") {
            use std::{fs::File, io::Write, path::PathBuf, sync::atomic::{AtomicUsize, Ordering}};
            static INDEX: AtomicUsize = AtomicUsize::new(0);
            let i = INDEX.fetch_add(1, Ordering::Relaxed);
            let mut bytes = Vec::new();
            for a in [m, root as usize, bits as usize, end, self.open.lens.len(),
                      self.open.spelling.len(), self.open.bands.len(), stats.thick] {
                bytes.extend_from_slice(&u32::try_from(a).unwrap().to_le_bytes());
            }
            for a in &self.open.edges[..m] {
                bytes.extend_from_slice(&a.to_le_bytes());
            }
            bytes.extend_from_slice(&self.open.lens);
            bytes.extend_from_slice(self.open.inline16.as_flattened());
            bytes.extend_from_slice(&self.open.spelling);
            for b in &self.open.bands {
                bytes.extend_from_slice(&b.0.to_le_bytes());
            }
            File::create(PathBuf::from(folder).join(format!("block{i:03}"))).unwrap().write_all(&bytes).unwrap();
        }
'''+s[i:]
p.write_text(s)
p = t / "out_tail_tour.rs"
s = p.read_text()
a = s.index("fn try_queue_crc")
b = s.index("    /// Direct-claim out-tail tour", a)
body = s[a:b]
body = body.replace("return self.try_direct_crc", 'eprintln!("short {root} {m}");\n            return self.try_direct_crc')
body = body.replace("(path, _, heads", "(path, npages, heads")
body = body.replace("        let mut d = 0;", '''        let safe_top = dst.len().checked_sub(npages * DIRECT_PAGE_BYTES)?;
        let mut evac = 0;
        let mut seen = 0;
        let mut d = 0;''')
body = body.replace("                d += spell_program_page(",'''                // Reconstruct the shipped page test and mid-page LONG crossing exactly.
                if evac == 0 {
                    if d + cnt * INLINE > safe_top {
                        evac = m - seen;
                    } else {
                        let mut pos = d;
                        for (i, raw) in queue[base..base + cnt * 2].chunks_exact(2).enumerate() {
                            let w = usize::from(u16::from_le_bytes([raw[0],raw[1]]));
                            if widths[w] != LONG {
                                pos += usize::from(widths[w]);
                            } else {
                                pos += long_word(&slots[w], long).len();
                                if pos + (cnt - i - 1) * INLINE > safe_top {
                                    evac = m - seen - i - 1;
                                    break;
                                }
                            }
                        }
                    }
                }
                seen += cnt;
                d += spell_program_page(''')
body = body.replace("        (d == dst.len()).then",'''        assert_eq!(seen, m);
        eprintln!("use {root} {m} {evac} {npages} {n} {d}");
        (d == dst.len()).then''')
assert "use {root}" in body and "seen += cnt;" in body
p.write_text(s[:a]+body+s[b:])
