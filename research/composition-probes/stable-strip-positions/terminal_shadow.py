"""Independent old wire, state and touched-position checks. No paid changes."""
from build import OSF
import rank_shadow


def install(src,change,append,test=False):
    rank_shadow.inject(src,change,"q3",test=True)
    path="src/open.rs"
    old=(src/path).read_text()
    start=old.index("    fn construct_ranks(")
    end=old.index("\n    }",start)+len("\n    }")
    code=old[start:end]
    assert code.count("if ns>=205")==1 and "unsafe" not in code
    ordinary=code.replace("construct_ranks(","ordinary_ranks(").replace("if ns>=205","if false && ns>=205")
    change(src,path,code,code+'\n    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]\n'+ordinary)
    append(src,path,"terminal_shadow.rs")
    term=OSF[:-3]+"/terminal.rs"
    take="        let (next, p, w, hi) = slots.consume(id, dst);"
    change(src,term,take,take+"""
        crate::open::POSITION_AUDIT.with(|a|a.borrow_mut().push([id,p,w,hi,dst]));""")
    if test:
        append(src,path,"rank_tests.rs")
        src0="        let result = kernel.construct_ranks(&r, work, crate::Kernels::detect().avx2);"
        change(src,path,src0,"""        let oracle=kernel.control_for_order(&r,work,crate::Kernels::detect().avx2);
"""+src0)
        change(src,path,"        let (counts, root, bits) = result?;","""        let verified=kernel.check_order(&r,work,oracle,result,false);
        let (counts, root, _bits) = result?;""")
        change(src,path,"        Some(kernel.audit_prefix(&r, work, bits))","        verified")
    else:
        point='        let built = self.open.construct_ranks(ranks, work, k.avx2);'
        change(src,path,point,"""        let expected=self.open.control_for_order(ranks,work,k.avx2);
"""+point+"""
        self.open.check_order(ranks,work,expected,built,true);""")
