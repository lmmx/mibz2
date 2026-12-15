"""Small structural deltas on top of the first working kernel."""

from pathlib import Path

HERE = Path(__file__).resolve().parent


def base_variant(t, arm, one):
    if arm == "dual":
        return t
    if arm == "emit":
        t = one(
            t,
            "mut n:u32, tape:&mut FlatSlice",
            "mut n:u32, bands:&mut Vec<Band>, tape:&mut FlatSlice",
        )
        t = one(
            t,
            "let word=tape.put(wx,wy);",
            "let word=tape.put(wx,wy);\n" + (HERE / "emit.rs").read_text(),
        )
        t = (
            t[: t.index("stats.steps=release_faces")]
            + """
        stats.steps=release_faces(a,x,y,n,bands,&mut tape)?;
        """
            + t[t.index("let spans=bands.len()/2;") :]
        )
        return t
    t = one(t, "let Kernel{bands,spelling,", "let Kernel{spelling,")
    # Preserve the active node array while depositing final edges.
    t = one(
        t,
        "let (hdr,arena)=edges.split_at_mut(4*ns);",
        """
        if 4*ns>m as usize { return None; }
        let bound=(3*ns+4+256*(spill.cuts.len()+1)).min(32768);
        let need=m as usize+4*bound;
        if edges.len()<need {edges.reserve_exact(need-edges.len());edges.resize(need,0);}
        let (edges,arena)=edges.split_at_mut(m as usize);
        let hdr=&mut edges[..4*ns];""",
    )
    t = one(t, "let mut taken=0;", "let mut taken=0; let mut ties=0;")
    t = one(t, "taken+=1;", "taken+=1; ties+=usize::from(u==v);")
    t = one(t, ") -> Option<usize> {", ") -> Option<(usize,usize)> {")
    t = one(t, "Some(taken)", "Some((taken,ties))")
    t = (
        t[: t.index("stats.steps=release_faces")]
        + """
        let (steps,ties)=release_faces(a,x,y,n,&mut tape)?;
        stats.steps=steps;
        let spans=count-ties;
        """
        + t[t.index("if !crate::open::lanes::fits") :]
    )
    t = (
        t[: t.index("        for pair in bands.")]
        + """
        let mut total=0;
        for &[tag,bot,w,node_word] in &a[1..=count] {
            if tag&bot&SOLVED==0 {continue;}
            total+=w;
            let dst=(bot-SOLVED) as usize;
            let a=(tag>>19)&255;
            let width=w as usize;
            """
        + t[t.index("// INSERT-SEAL") :]
    )
    t = one(t, "self.extra.clear();", "assert_eq!(total,m); self.extra.clear();")
    if arm == "scan":
        return t
    if arm == "pack":
        t = one(
            t,
            "        let mut total=0;",
            """
        let mut k=0;
        for i in 1..=count {
            let slot=a[i];
            a[k]=slot;
            k+=usize::from(slot[0]&slot[1]&SOLVED!=0);
        }
        assert_eq!(k,spans);
        let mut total=0;""",
        )
        return one(
            t,
            "in &a[1..=count] {\n            if tag&bot&SOLVED==0 {continue;}",
            "in &a[..spans] {",
        )
    raise ValueError(arm)


def keyed(t, arm, one):
    parent = {
        "key_emit": "emit",
        "key_pack": "pack",
        "key_mask": "pack",
        "batch": "emit",
    }[arm]
    t = base_variant(t, parent, one)
    t = (
        t[: t.index("    let mut y=0usize;")]
        + (HERE / "keys.rs").read_text()
        + t[t.index("    (widest<=CERTIFIED_WIDTH)") :]
    )
    if arm == "key_mask":
        t = (
            t[: t.index("            if t>=SOLVED {")]
            + (HERE / "branch.rs").read_text()
            + t[t.index("            y=if u==v{py}else{y};") :]
        )
    if arm == "batch":
        k = t.index("            bands.push(")
        t = (
            t[:k]
            + """
            bands.extend_from_slice(&[Band(((top as u64)<<32)|dst as u64),Band(((w as u64)<<32)|word as u64)]);
            if u==v {
                x=px;
                y=py;
            } else if u>v {a[x][2]=u-v; y=py;}else{a[y][2]=v-u; x=px;}
"""
            + t[t.index("            continue;", k) :]
        )
    return t


def variant(t, arm, one):
    if arm in ("tickets", "literals"):
        return literal(t, arm, one)
    if arm in ("pair", "single"):
        return split_final(t, arm, one)
    if arm in ["key_emit", "key_pack", "key_mask", "batch"]:
        return keyed(t, arm, one)
    return base_variant(t, arm, one)


def split_final(t, arm, one):
    t = keyed(t, "key_emit", one)
    t = one(t, "if ns<256", "if m>262_144 || ns<256")
    i = t.index("        let word=tape.put(wx,wy);")
    k = t.index("        if u>v {", i)
    t = t[:i] + (HERE / "final.rs").read_text() + t[k:]
    i = t.index("            let tag=(pair[0].0>>32)")
    k = t.index("// INSERT-SEAL", i)
    t = t[:i] + (HERE / "operand.rs").read_text() + t[k:]
    return t


def seal_final(seal, arm, one):
    if arm not in ("pair", "single", "tickets", "literals"):
        return seal
    seal = one(
        seal,
        "let (p, wlen) = tape.get(node_word);",
        """let (p,lp) = tape.get(wx);
                let (q,lq) = tape.get(wy);
                let wlen = lp+lq;""",
    )
    joined = """{
                        // lp < 16. Only the first wlen bytes are part of the result.
                        let u=u128::from_le_bytes(tape.short_array(p));
                        let v=u128::from_le_bytes(tape.short_array(q));
                        let mask=(1u128<<(lp*8))-1;
                        ((u&mask)|(v<<(lp*8))).to_le_bytes()
                    }"""
    if arm == "single":
        joined = "if wx==0 || wy==0 {tape.short_array(p|q)} else " + joined
    seal = one(
        seal, "let mut arr = tape.short_array(p);", "let mut arr = " + joined + ";"
    )
    seal = one(
        seal,
        "spelling.extend_from_slice(tape.bytes(p, wlen));",
        """spelling.extend_from_slice(tape.bytes(p, lp));
                    spelling.extend_from_slice(tape.bytes(q, lq));""",
    )
    return seal


def literal(t, arm, one):
    t = split_final(t, "pair", one)
    meth = (HERE / "literal.rs").read_text()
    if arm == "tickets":
        meth = meth.replace("FREE_LITERAL", "bands.push(Band(loc));")
        meth = meth.replace(
            "PAID_BODY",
            "bands.extend_from_slice(&[Band(loc|(1u64<<63)),Band(labels)]);",
        )
        t = one(t, "let mut taken=0;", "let mut taken=0;let mut live=0;")
        meth = one(meth, "if wx|wy==0 {", "live+=1; if wx|wy==0 {")
        t = one(t, ") -> Option<usize> {", ") -> Option<(usize,usize)> {")
        t = one(t, "Some(taken)", "Some((taken,live))")
        t = one(
            t,
            "stats.steps=release_faces(a,x,y,n,bands,&mut tape)?;",
            "let (steps,spans)=release_faces(a,x,y,n,bands,&mut tape)?;",
        )
        t = one(t, "let spans=bands.len()/2;", "stats.steps=steps;")
        t = one(
            t,
            "for pair in bands.chunks_exact(2) {",
            "let mut pos=0; while pos<bands.len(){",
        )
        t = one(t, "let loc=pair[0].0;", "let loc=bands[pos].0;pos+=1;")
        i = t.index("            let wx=pair[1].0 as u32;")
        k = t.index("            let src=", i)
        t = (
            t[:i]
            + """
            let code=if loc>>63==0 {a}else{
                let labels=bands[pos].0;
                pos+=1;
                let wx=labels as u32;
                let wy=(labels>>32) as u32;
                // INSERT-SEAL
                code
            };
"""
            + t[k:]
        )
        t = one(t, "let epoch=(tag>>27)&15;", "let epoch=(tag>>27)&3;")
    else:
        meth = meth.replace(
            "FREE_LITERAL",
            "literals.extend_from_slice(&[loc as u32,(loc>>32) as u32]);",
        )
        meth = meth.replace(
            "PAID_BODY", "bands.extend_from_slice(&[Band(loc),Band(labels)]);"
        )
        t = one(
            t,
            "bands:&mut Vec<Band>, tape:",
            "bands:&mut Vec<Band>, literals:&mut Vec<u32>, tape:",
        )
        t = one(
            t,
            "stats.steps=release_faces(a,x,y,n,bands,&mut tape)?;",
            """
            let literals=&mut self.extra;
            literals.clear();
            stats.steps=release_faces(a,x,y,n,bands,literals,&mut tape)?;""",
        )
        t = one(
            t, "let spans=bands.len()/2;", "let spans=(bands.len()+literals.len())/2;"
        )
        t = one(
            t,
            "for pair in bands.chunks_exact(2) {",
            """
        for lit in literals.chunks_exact(2){
            let tag=lit[1]>>1;
            let dst=(lit[0]&0x3ffff) as usize;
            let width=(((u64::from(lit[0])|(u64::from(lit[1])<<32))>>18)&32767) as usize+1;
            let src=((tag&START)<<1) as usize;
            let epoch=(tag>>27)&3;
            let packed=((tag>>19)&255)<<bits | epoch<<16;
            crate::open::outq::fill_fwd_overlap(&mut edges[dst..dst+width],&queue[src..src+2*width],packed);
        }
        for pair in bands.chunks_exact(2) {""",
        )
    return one(t, (HERE / "final.rs").read_text(), meth)
