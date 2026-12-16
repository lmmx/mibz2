"""Apply the overlap variant only to the private source tree."""

from pathlib import Path


def graft(huff: Path) -> None:
    src = huff.read_text()

    def sub(before: str, after: str) -> None:
        nonlocal src
        if src.count(before) != 1:
            raise ValueError(f"ambiguous source point: {before!r}")
        src = src.replace(before, after)

    sub(
        "pub(crate) struct Huff {",
        Path(__file__).with_name("join.rs").read_text()
        + "\npub(crate) struct Huff {\n    suffix: [u64; 256],\n    extend: bool,",
    )
    sub("            lut: [0; LUT_LEN],", """            suffix: [0; 256],
            extend: false,
            lut: [0; LUT_LEN],""")
    sub("""            self.fill_triples(min_l as u32);
        }
    }""", """            self.fill_triples(min_l as u32);
        }
        self.prepare_suffix(build_triples);
    }""")
    sub("""        if self.multi {
            // `PRE_STEPS` lookups""", """        if self.extend {
            // Three joint steps take <=45 bits and write <=12 bytes.
            // Slow symbols either consume <=10 bits or refill themselves.
            batches!(BATCH_SYMS, |batch, bk| {
                joint!(self, r, ck, batch, bk);
                joint!(self, r, ck, batch, bk);
                joint!(self, r, ck, batch, bk);
                r.refill(data);
            });
        } else if self.multi {
            // `PRE_STEPS` lookups""")
    sub("""                r.skip_short_shl_low4(e);
                let idx = ck & CHUNK_MASK;""", """                r.skip_short(u32::from(ADVANCE[(e & 63) as usize]));
                let idx = ck & CHUNK_MASK;""")
    huff.write_text(src)
