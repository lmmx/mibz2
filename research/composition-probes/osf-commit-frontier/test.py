"""Extend the staged decoder's own tests. Keep timing binaries uninstrumented."""
from stage import HERE, extract
from change import patch, replace
from pathlib import Path
import os, shutil, sys, subprocess as sp

dest = Path(sys.argv[1]).resolve()
src = dest/"src"
arm = sys.argv[2]
extract(dest,full=True)
patch(src,arm)
f=src/"open/commit.rs"
with f.open("a") as w:
    w.write("\n#[cfg(test)]\nmod tests;\n")
f.with_suffix("").mkdir()
shutil.copyfile(HERE/"seams.rs",src/"open/commit/tests.rs")
f=src/"open/spirals.rs"
s=replace(f.read_text(),'fn off_cycle_thick_strip_is_exact() {','fn off_cycle_thick_strip_is_exact() {\n    let mut rebuilt=0;')
s=replace(s,'''        assert!(out == want, "vocabulary {vocab}, {k} off-cycle rows");
    }
}''','''        assert!(out == want, "vocabulary {vocab}, {k} off-cycle rows");
        kernel.tour.status = super::commit::Status::Armed(crate::Kernels::detect());
        out.clear();
        kernel.run::<true,true>(r.records(),col.len(),p,LIMIT,&mut out);
        match std::mem::take(&mut kernel.tour.status) {
            super::commit::Status::Rebuild => {
                rebuilt += 1;
                out.clear();
                kernel.run::<true,true>(r.records(),col.len(),p,LIMIT,&mut out);
            }
            super::commit::Status::Done(_) => panic!("accepted a short raw lap"),
            _ => {}
        }
        assert_eq!(out,want);
    }
    assert!(rebuilt>0);
}''')
f.write_text(s)
os.environ["RUSTFLAGS"]="-C target-cpu=native"
sp.run(["taskset","-c","0-3","cargo","test","--lib","--locked","--offline","--config",
        "profile.test.opt-level=2","--",*sys.argv[3:],"--test-threads=1"],cwd=dest,check=True)
