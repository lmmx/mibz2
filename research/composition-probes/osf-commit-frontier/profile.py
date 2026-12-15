from change import HERE, patch, replace
from stage import FLAGS,FLAT,extract
from pathlib import Path
import subprocess as sp, sys

d=Path(sys.argv[1]).resolve()
extract(d)
trial=sys.argv[2]=="fused"
patch(d/"src","commit" if trial else sys.argv[2])
f=d/"src/open/commit.rs"
s=f.read_text()
s=replace(s,"    raw: usize,","    raw: usize,\n    pieces: Vec<Piece>,")
s=replace(s,"            raw: 0,","            raw: 0,\n            pieces: vec![],")
s=replace(s,"self.settle(out, d, top, n, false)", "self.settle::<0>(out,d,top,n,false,&[])")
s=replace(s,"self.settle(out, &mut d, None, n, true)", "self.settle::<0>(out,&mut d,None,n,true,&[])")
s=replace(s,"fn settle(", "fn settle<const MODE:u8>(")
s=replace(s,"        last: bool,", "        last: bool, grant: &[Run],")
s=replace(s,"        self.status = Status::Done(!self.reg);",'''        if let Status::Armed(k)=self.status { profile(&self.pieces,n,&out[..d],self.reg,k); }
        self.status = Status::Done(!self.reg);''')
s=replace(s,"        if find_runs(&out[at..*d], runs, k).is_err() && last {",'''        if matches!(MODE,2|4) {
            runs.clear(); runs.extend_from_slice(grant);
        } else if find_runs(&out[at..*d], runs, k).is_err() && last {''')
s=replace(s,"        let mut carry = if last",'''        if MODE==0 {
            self.pieces.push(Piece { bytes: out[self.dest..*d].to_vec(), edits:runs.clone(), top,last });
        }
        let mut carry = if last''')
s=replace(s,"        if end > self.fed {","        if !matches!(MODE,3|4) && end > self.fed {")
probe=(HERE/"probe.rs").read_text()
if trial:
    from fused import fuse
    s=fuse(d/"src",s,True)
    probe=probe.replace("time::<3>,time::<4>", "time::<7>,time::<4>")
f.write_text(s+"\n"+probe)
driver=(HERE/"borrowed.rs").read_text().replace('5, Some(4)', '2, Some(1)')
(d/"borrowed.rs").write_text(driver)
sp.run(FLAGS+FLAT+["--crate-type","rlib","--crate-name","mibz2","src/lib.rs"],cwd=d,check=True)
sp.run(FLAGS+["borrowed.rs","--extern","mibz2=libmibz2.rlib","-o","read"],check=True,cwd=d)
