"""Instrument private copies. Abort on changed source anchors."""

from pathlib import Path
import sys

here = Path(__file__).resolve().parent
out = Path(sys.argv[1])
base = out / "src/open/endpoint/out_scratch_flat"


def replace(path, before, after):
    """Reject stale or ambiguous source anchors."""
    s = path.read_text()
    assert s.count(before) == 1, before
    path.write_text(s.replace(before, after))


pair = base / "pair_price.rs"
(base / "pair_price/count.rs").write_bytes((here / "count.rs").read_bytes())
replace(pair, "mod tape;", "mod tape;\nmod count;")
replace(
    pair,
    "let mut steps = 0;\n    let a",
    """let mut steps = 0;
    let mut raw=count::Trace::default();
    let mut trees=count::Trees::default();
    let mut trace=count::Trace::default();
    let a""",
)
replace(base / "eliminate.in", "meta, wx, wy);", "meta, wx, wy); trees.join(wx,wy,word);")
replace(
    pair,
    "let stop = Some(e.tape.stop);",
    """
    for (i,&[z,r]) in meta.pairs.iter().enumerate() {
        if CUT != 0 && r==0 {
            let h=i as u32+1;
            trees.roots.insert(z,h);
            trees.shape.insert(z,trees.get(h));
        }
    }
    let stop = Some(e.tape.stop);""",
)
replace(
    base / "seal.in",
    "bands.push(Band::new(k + width, dst, code));",
    """
                if wlen>=INLINE {
                    let h=trees.roots.get(&node_word);
                    let key=(*h.unwrap_or(&node_word) as u128)<<8 | a as u128;
                    let handle=(trees.get(node_word) as u64)<<8 | a as u64;
                    let bytes=crate::open::long_word(&inline16[code as usize],spelling);
                    assert_eq!(bytes.len(),wlen+1);
                    let root=*h.unwrap_or(&node_word);
                    let mut leaves=0;
                    if tagged {
                        let mut todo=vec![root];
                        while let Some(u)=todo.pop() {
                            if u & hill::DAG_BIT == 0 {leaves+=1;}
                            else {
                                let (l,r,_)=meta.dag[(u & hill::DAG_MASK) as usize];
                                todo.extend([l,r]);
                            }
                        }
                    }
                    trace.see(bands.len(),key,handle,bytes,tagged || h.is_some(),leaves);
                    let fields=(trees.raw[&root]<<8) | a as u128;
                    raw.see(bands.len(),fields,handle,bytes,tagged || h.is_some(),leaves);
                }
                bands.push(Band::new(k + width, dst, code));""",
)
replace(
    pair,
    'let cursors = include!("seal.in");',
    """let cursors = include!("seal.in");
    let arm:String=match (HILL,DAG,COPY,CUT) {
        (_,true,32,_)=>"N1".into(), (_,true,16,_)=>"N2".into(),
        (false,_,_,0)=>"flat".into(), (true,_,_,0)=>"D1".into(),
        (true,_,_,n)=>format!("H{n}"), (false,_,_,n)=>format!("P{n}"),
    };
    trace.emit(b.id,&arm,trees.joins);
    raw.emit(b.id,&format!("{arm}-fields"),trees.joins);""",
)

# Keep the original block selection, return walks and tokenization intact.
extra = out / "extra"
bins = extra / "src/bin"
bins.mkdir(parents=True, exist_ok=True)
(extra / "Cargo.toml").write_text("""[package]
name = "seal-observers"
version = "0.1.0"
edition = "2021"
[dependencies]
mibz2 = { path = "../../.." }
""")
for src, name in [("mathematical-sourcing", "nested"), ("big-leaps", "leaps")]:
    path = here.parents[1] / "explorations" / (src + "-2026-12-20") / "harness/src/main.rs"
    (bins / (name + ".rs")).write_text(
        path.read_text()
        + "\n#[allow(dead_code)] mod count {\n"
        + (here / "count.rs").read_text()
        + "\n}\n"
    )

nested = bins / "nested.rs"
replace(
    nested,
    "let mut sum_refs = 0u64;",
    """
            let mut sum_refs = 0u64;
            let mut codes=count::Trace::default();
            let mut tree=count::Trace::default();
            let mut expanded=count::Trace::default();
            let mut prefixes=HashMap::new();
            let mut pos=0;
            let mut dictionary=vec![&[][..];word_to_id.len()];
            for (&w,&id) in &word_to_id {dictionary[id as usize]=w;}
            let mut spelling=Vec::new();
            let mut tokens=Vec::new();""",
)
replace(
    nested,
    "sum_refs += buf.len() as u64;",
    """
                sum_refs += buf.len() as u64;
                spelling.clear();
                tokens.clear();
                let mut handle=0u64;
                let mut key=0u128;
                for &t in &buf {
                    let token=u16::try_from(t+1).unwrap();
                    key=(key<<16)|token as u128;
                    tokens.extend(token.to_le_bytes());
                    spelling.extend(dictionary[t as usize]);
                    let next=prefixes.len() as u64+1;
                    handle=*prefixes.entry((handle,t)).or_insert(next);
                }
                let overflow=buf.len()>8;
                // Nonzero low digits distinguish inline from fresh tape references.
                if overflow { key=(j as u128)<<16; }
                codes.see(pos,key,handle,&tokens,overflow,0);
                // A nonempty prefix has its own parent node on each disjoint walk.
                let root=if buf.len()==1 {key} else {(j as u128)<<16};
                tree.see(pos,root,handle,&spelling,true,0);
                expanded.see(pos,key,handle,&spelling,overflow,0);
                pos+=1;""",
)
replace(
    nested,
    "c2_sum_refs[si] += sum_refs;",
    """
            let label=["quote","top4","top16","top1"][si];
            tree.emit(blk_idx,&format!("{label}-tree"),sum_refs as usize);
            codes.emit(blk_idx,label,sum_refs as usize);
            expanded.emit(blk_idx,&format!("{label}-bytes"),sum_refs as usize);
            c2_sum_refs[si] += sum_refs;""",
)

leaps = bins / "leaps.rs"
replace(
    leaps,
    'Path::new("corpora/wikidata.bz2")',
    "Path::new(&std::env::args().nth(1).unwrap()).to_owned()",
)
replace(
    leaps,
    'Path::new("research/explorations/big-leaps-2026-12-20/results")',
    'Path::new("target/seal-reference")',
)
replace(leaps, "fn slp_wordiet_census(", "fn slp_wordiet_census(block:usize,")
replace(leaps, "slp_wordiet_census(&l,", "slp_wordiet_census(idx,&l,")
replace(
    leaps,
    "let mut lazy_ops = 0u64;",
    """
    let mut lazy_ops = 0u64;
    let mut trace=count::Trace::default();
    let mut work=HashMap::new();
    let mut ids=vec![0u64];
    let mut pairs=HashMap::new();
    for &(x,y,_) in &slp.nodes[1..] {
        let id=if x==u32::MAX {y as u64} else {
            let next=pairs.len() as u64+256;
            *pairs.entry((ids[x as usize],ids[y as usize])).or_insert(next)
        };
        ids.push(id);
    }
    for (pos,&root) in sealed_long_slps.iter().enumerate() {
        let mut stack=vec![root];
        let mut value=Vec::new();
        while let Some(h)=stack.pop() {
            let (x,y,_)=slp.nodes[h as usize];
            if x==u32::MAX {value.push(y as u8)} else {stack.extend([y,x]);}
        }
        assert_eq!(value.len(),slp.nodes[root as usize].2 as usize);
        trace.see(pos,root as u128,ids[root as usize],&value,true,slp.eval_steps(root,&mut work) as usize);
    }
    trace.emit(block,"L13",puts as usize);""",
)
