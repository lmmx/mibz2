"""Generate only safe terminal-position changes in a disposable Q3 export."""
from pathlib import Path
import rank_query
from build import OSF
from e7 import replace

ROOT=Path(__file__).resolve().parent
OPEN="src/open.rs"


def install(src,change,append,mode,arm):
    assert arm in ("d04","d02")
    rank_query.apply(src,change,append,"q3")
    moved=arm=="d04"
    append(src,"src/open/outq.rs","terminal_cursor.rs")
    source=(src/OSF).read_text()
    # Reuse all literal, inline, LONG, suffix and quartet decisions.
    pos=source.index("                let (p, wlen) = tape.get(node_word);",
                     source.index("    fn induced_out_scratch_flat_with<L: Links>("))
    end=source.index("                bands.push(Band::new(k + width, dst, code));",pos)
    body=source[pos:end].replace("super::super::","crate::open::")
    assert "unsafe" not in body
    prog=(ROOT/"two_orders.rs").read_text()
    prog=replace(prog,"// CELL",(ROOT/f"{arm}_cell.rs").read_text())
    prog=replace(prog,"ORDER_START","(m as usize+31).max(5*ns)" if moved else "5*ns")
    prog=replace(prog,"// STORAGE",(ROOT/f"{arm}_storage.rs").read_text())
    live="slots.0" if moved else "live"
    prog=replace(prog,"live(0).1",live+"[0][1]>>16")
    prog=replace(prog,"live(0).0",live+"[0][0]>>16")
    assert prog.count("read(id)")==2
    prog=prog.replace("read(id)",live+"[id as usize]")
    prog=replace(prog,"                // DICTIONARY\n",body)
    finish="""ordered_wire(slots,first_b,&work[..offset+62],hdr,m,rle_meta);""" if moved else """
        let (prefix,tail)=work.split_at_mut(offset+keep);
        ordered_wire(Cells(tail.as_chunks_mut::<8>().0),first_b,&prefix[..offset+62],edges,m,rle_meta);"""
    prog=replace(prog,"// FINISH",finish)
    assert "unsafe" not in prog.replace("forbid(unsafe_code)","")
    (src/(OSF[:-3]+"/terminal.rs")).write_text(prog)
    cfg='#[cfg(all(feature = "front-ranks", target_arch = "x86_64", not(feature = "elim-pair33")))]'
    with (src/OSF).open("a") as f:
        f.write("\n"+cfg+"\nmod terminal;\n")
    old="        let need = (5 * ns + 4 * Self::nodes_most(ns)).max(m as usize);"
    pre="(5*ns).max(m as usize+31)+4*Self::nodes_most(ns)" if moved else "need.max(m as usize+31)"
    change(src,OPEN,old,old+"""
        #[cfg(not(feature = "elim-pair33"))]
        let ordered=if ns>=205 && m>32768 && self.rle_meta.enabled {
            heads.order_space(m).filter(|&extra| Self::nodes_most(ns)+extra<=65536)
        } else {None};
        #[cfg(not(feature = "elim-pair33"))]
        let need=if ordered.is_some() {"""+pre+"""} else {need};""")
    old="        let tape = heads.free_offset(STRIDE);\n        let cursors = self.induced_rank_edges("
    change(src,OPEN,old,"""        let tape = heads.free_offset(STRIDE);
        #[cfg(not(feature = "elim-pair33"))]
        if let Some(extra)=ordered {
            let bits=u32::BITS-(m-1).leading_zeros();
            if let Some(ok)=self.ordered_reduce(r,heads,out,tape,extra,bits,&mut stats) {
                kernel_hit!(RankBuilt);
                if !ok { return None; }
                stats.table_bytes=4*m as usize;
                self.rle_meta.enabled=false;
                return Some((stats,r.mark,bits));
            }
        }
        let cursors = self.induced_rank_edges(""")
