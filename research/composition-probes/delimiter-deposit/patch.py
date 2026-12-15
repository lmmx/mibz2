from pathlib import Path

HERE = Path(__file__).resolve().parent


def add(r, setup, step, variant):
    s = r.read_text()
    j = s.index("pub(crate) fn split_front")
    k = s.index('#[cfg(target_arch = "x86_64")]', j)
    fun = s[j:k]
    fun = fun.replace("fn split_front", "fn deposit_front")
    fun = fun.replace(
        "let n=unsafe { split_avx2(b,&b.syms.bytes,f) }?;",
        """unsafe { deposit(b,&b.syms.bytes,f) }?;
        let n=unsafe {dense_step(b,f)}?;""",
    )
    assert "split_avx2" not in fun
    first = s[k : s.index("    let end = m;", k)]
    first = (
        first.replace("fn split_avx2", "fn deposit")
        .replace("Option<usize>", "Option<()>")
        .replace("    use std::mem::MaybeUninit;", "")
    )
    table = (HERE / "table.rs").read_text()
    dep = (HERE / "deposit.rs").read_text()
    if variant in ("ahead", "fused"):
        table = (HERE / "ahead_table.rs").read_text()
        dep = (HERE / "ahead.rs").read_text()
    price = (
        (HERE / "price.rs").read_text().replace("SETUP", setup).replace("ADVANCE", step)
    )
    r.write_text(s + "\n" + table + "\n" + fun + "\n" + first + dep + "\n" + price)


def fuse(r, o, m, step):
    s = r.read_text().replace(
        "pub(crate) struct Split {",
        """pub(crate) struct Split {
    pub seq:Option<[u8;256]>,
    pub marked:usize,""",
    )
    a = s.index("pub(crate) fn deposit_front")
    b = s.index('#[cfg(target_arch = "x86_64")]', a)
    fun = (
        s[a:b]
        .replace("fn deposit_front", "fn routed_front")
        .replace("let n=unsafe {dense_step(b,f)}?;", "let n=locate(b,f)?;")
    )
    assert "dense_step" not in fun
    r.write_text(
        s + "\n" + (HERE / "fuse.rs").read_text().replace("ADVANCE", step) + "\n" + fun
    )
    s = o.read_text()
    a = s.index("#[inline(never)]\nfn events<const LOCAL:bool>")
    b = s.index("impl Kernel { fn split_only(", a)
    scatter = (
        s[a:b]
        .replace("fn events<", "fn moved<")
        .replace("mut pos:u32)->", "mut pos:u32,dec:&mut crate::runs::Move)->")
        .replace("let a=r as u8 as usize;", "let a=dec.read(r as u8);")
    )
    first = s[b:].replace("fn split_only(", "fn moved_only(")
    a = first.index("        let mut prev=0;")
    b = first.index("        let ns=st.ns;", a)
    first = first[:a] + (HERE / "consumer.rs").read_text() + first[b:]
    o.write_text(s + "\n" + scatter + "\n" + first)
    m = m.replace(
        "2=>crate::runs::supplied(z,d,&mut self.r,k,false),",
        "2=>crate::runs::deposit_front(z,&mut self.r,k),",
    )
    m = m.replace(
        "_=>crate::runs::deposit_front(z,&mut self.r,k),",
        "_=>crate::runs::routed_front(z,&mut self.r,k),",
    )
    m = m.replace(
        "        if arm!=0 {",
        """        if arm==3 {return self.kernel.moved_only(&self.r.split,n,p,&mut self.out);}
        if arm!=0 {""",
    )
    m = m.replace(
        'assert_eq!(&b[1].r.split.events,&b[3].r.split.events,"event mismatch");',
        """assert_eq!(&b[1].r.split.events,&b[2].r.split.events,"event mismatch");
            assert_eq!(&d.words,&b[3].r.split.events,"rank mismatch");""",
    )
    m = m.replace('"word", "fused"', '"ahead", "fused"')
    assert '"ahead", "fused"' in m
    return m
