"""Untimed public reader exercise. Compile a diagnostic copy, then compare to stock bytes."""
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

here = Path(__file__).resolve().parent
src, fingerprint, reference = map(Path, sys.argv[1:])
features = json.loads(json.loads(fingerprint.read_text())['features'])
flags = [arg for f in features for arg in ['--cfg', f'feature="{f}"']]
with tempfile.TemporaryDirectory() as tmp:
    wd = Path(tmp)
    root = wd/'src'
    shutil.copytree(src,root)
    p = root/'stream.rs'
    text = p.read_text()
    for old,new in [
        ('    next_probe: u64,', '    next_probe: u64,\n    counts: [u64; 6],'),
        ('        self.hits.clear();','        self.counts[0] += 1;\n        self.hits.clear();'),
        ('        crate::pooled::find_blocks(data, 0, end, &mut self.hits);',
         '        self.counts[1] += end as u64;\n        crate::pooled::find_blocks(data, 0, end, &mut self.hits);'),
        ('        self.bytes.clear();',
         '        self.counts[2] += (stop-start) as u64;\n        self.bytes.clear();'),
        ('            .map(|_| bit);','            .map(|_| bit);\n        self.counts[3] += self.pending.is_some() as u64;'),
        ('                    return Some((b, used));',
         '                    self.counts[4] += 1; self.counts[5] += b.syms.bytes.len() as u64; return Some((b, used));'),
    ]:
        assert text.count(old) == 1,old
        text = text.replace(old,new)
    p.write_text(text+'''
impl Drop for Ahead {
    fn drop(&mut self) {
        let [n,p,c,s,h,a] = self.counts;
        eprintln!("coverage {n} {p} {c} {s} {h} {a}");
    }
}
''')
    lib = wd/'libmibz2.rlib'
    subprocess.run(['rustc','--edition=2021','--crate-type=rlib','--crate-name','mibz2',
                    '-C','opt-level=1',*flags,root/'lib.rs','-o',lib],check=True)
    exe = wd/'check'
    subprocess.run(['rustc','--edition=2021','-O','--extern','mibz2='+str(lib),
                    here/'check.rs','-o',exe],check=True)
    print('input T probes searched_bytes copied_bytes sent accepted accepted_bytes cmp')
    names = [line.split()[1] for line in (here/'outputs.sha256').read_text().splitlines()]
    for t,name in [(2,'wikidata')]+[(10,x) for x in names]:
        cmd = [exe,str(t),Path('corpora')/(name+'.bz2')]
        with subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as child:
            subprocess.run(['cmp','-',reference/name],stdin=child.stdout,check=True,timeout=300)
            lines = child.stderr.read().decode().splitlines()
            assert child.wait(timeout=20)==0,lines
        counters = [r.split()[1:] for r in lines if r.startswith('coverage ')]
        assert len(counters)==int(t==10),lines
        values = list(map(int,counters[0])) if counters else [0]*6
        assert values[4] <= values[3] <= values[0]
        print(name,t,*values,'equal',flush=True)
