"""Instrument a private copy of the final patch. No change to any timed arm."""
import json
import pathlib
import subprocess
import sys
import tempfile
import shutil
src, fingerprint, out = map(pathlib.Path, sys.argv[1:])
features = json.loads(json.loads(fingerprint.read_text())['features'])
flags = [arg for f in features for arg in ['--cfg', f'feature="{f}"']]
with tempfile.TemporaryDirectory() as tmp:
    root = pathlib.Path(tmp)/'src'
    shutil.copytree(src, root)
    p = root/'stream.rs'
    text = p.read_text()
    def replace(old,new):
        global text
        assert text.count(old)==1,old
        text=text.replace(old,new)
    replace('    next_probe: u64,','''    next_probe: u64,
    pub(crate) measured: [u128; 6],''')
    replace('        if let Some(expected) = self.pending {','''
        let t = std::time::Instant::now();
        let value = self.inner(at,level,data);
        self.measured[0] += t.elapsed().as_nanos();
        value
    }
    fn inner(&mut self, at:u64, level:u32, data:&[u8]) -> Option<(block::CompactSymbols,u64)> {
        if let Some(expected) = self.pending {''')
    replace('            let (bit, l, bytes, used, value)', '''            let recv = std::time::Instant::now();
            let (bit, l, bytes, used, value)''')
    replace('            self.bytes = bytes;', '''            self.measured[1] += recv.elapsed().as_nanos();
            self.bytes = bytes;''')
    replace('                    return Some((b, used));','''                    self.measured[2] += 1;
                    return Some((b, used));''')
    replace('        crate::pooled::find_blocks(data, 0, end, &mut self.hits);','''        self.measured[3] += end as u128;
        let find = std::time::Instant::now();
        crate::pooled::find_blocks(data, 0, end, &mut self.hits);
        self.measured[4] += find.elapsed().as_nanos();''')
    replace('        self.bytes.clear();','''        self.measured[5] += (stop-start) as u128;
        self.bytes.clear();''')
    p.write_text(text)
    lib = root/'lib.rs'
    lib.write_text(lib.read_text()+'''
fn main() {
    use stream::{Scanner, SliceSource, Ahead, CompactEvent};
    println!("input round total_ns hint_ns recv_ns accepted probe_bytes find_ns copied_bytes");
    for name in std::env::args().skip(1) {
        let input=std::fs::read(&name).unwrap();
        for i in 0..4 {
            let start=std::time::Instant::now();
            let mut a=Scanner::new(SliceSource(&input));
            let mut hint=Ahead::default();
            let mut buf=block::SymBuf::default();
            while let CompactEvent::Block{symbols,..}=a.next_ahead(buf,Some(&mut hint)).unwrap() {
                buf=symbols.syms;
                std::hint::black_box(&buf);
            }
            let [all,recv,got,probe,find,copy]=hint.measured;
            drop((a,hint));
            let total=start.elapsed().as_nanos();
            println!("{name} {i} {total} {all} {recv} {got} {probe} {find} {copy}");
        }
    }
}
''')
    subprocess.run(['rustc','--edition=2021','-O','-C','codegen-units=1',
                    '--crate-name','observe_scan',*flags,lib,'-o',out],check=True)
