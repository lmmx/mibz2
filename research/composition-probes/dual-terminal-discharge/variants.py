"""Small structural deltas on top of the first working kernel."""

from pathlib import Path

HERE = Path(__file__).resolve().parent


def variant(t, arm, one):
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
