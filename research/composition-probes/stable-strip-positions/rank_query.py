"""Private direct query only. Preserve the complete stock query on older paths."""
from pathlib import Path
from textwrap import indent

import w1

P=Path(__file__).resolve().parent
OPEN="src/open.rs"
EDIT="src/open/interval_rle.rs"
CAPTURE="src/open/out_tail_tour/program.rs"


def apply(src,change,append,arm):
    assert arm in ("q3","b4")
    q=arm=="q3"
    original=(src/EDIT).read_text()
    w1.apply(src,change)
    if q:
        file=src/OPEN
        body=file.read_text()
        lo=body.index("        // One cursor per byte. Every band")
        hi=body.index("        self.rle_meta.enabled = false;",lo)
        file.write_text(body[:lo]+body[hi:])
        old="plan.capture::<false>(&mut self.open, n, stats.retained, root, bits, scratch)"
        change(src,OPEN,old,old[:-1]+", None)")
        change(src,OPEN,
               "let captured = plan.capture::<true>(&mut self.open, n, stats.retained, root, bits, scratch);",
               """let heads = ranks.queues.heads.as_ref()?;
        let queues = outq::PrefixQueues {
            out: &work[..heads.free_offset(STRIDE)],
            spill: &ranks.queues.spill,
            heads,
            thin: &ranks.thin.0,
        };
        let captured = plan.capture::<true>(
            &mut self.open, n, stats.retained, root, bits, scratch, Some(queues),
        );""")
        change(src,CAPTURE,"""        scratch: &mut Vec<u8>,
    ) -> Option<usize> {""","""        scratch: &mut Vec<u8>,
        queues: Option<super::super::outq::PrefixQueues<'_>>,
    ) -> Option<usize> {""")
        old="interval_rle::edited_length::<ORDERED>(o, n, m, root, bits)"
        change(src,CAPTURE,old,old[:-1]+", queues)")
        change(src,EDIT,"""    bits: u32,
) -> Option<usize> {""","""    bits: u32,
    queues: Option<super::outq::PrefixQueues<'_>>,
) -> Option<usize> {""")
        append(src,"src/open/outq.rs","q3_queue.rs")
    # Pull the old generation straight from the base. This also removes
    # the W1-specific predicates and leaves the common suffix tail intact.
    start="            // 2. Single-hop"
    end="            // 4. Interior bands"
    a=original.index(start)
    b=original.index(end,a)
    base=original[a:b]
    begin=base.index("            let edges =")
    stop=base.index("            let ret_start")
    old=base[:begin]+base[stop:]
    hit="            let hits = &mut o.rle_meta.hits;"
    assert old.count(hit)==1
    old=old.replace(hit+"\n","")
    source=("queues?, &o.rle_meta.ret_start" if q else
            "&o.bands, &o.rle_meta.aa_band_starts")
    body=base[begin:stop]+hit+"""
            if ORDERED {
                let prefix = Prefix { edges, lens, inline: inline16, spelling, bits, mask };
                prefix.find(
                    """+source+""",
                    &o.rle_meta.suffix_bands, hits,
                )?;
            } else {
"""+indent(old.rstrip(),"    ")+"""
            }

"""
    file=src/EDIT
    text=file.read_text()
    a=text.index(start)
    b=text.index(end,a)
    file.write_text(text[:a]+body+text[b:])
    append(src,EDIT,arm+".rs")
    if not q:
        import b4
        b4.builder(src,change)
