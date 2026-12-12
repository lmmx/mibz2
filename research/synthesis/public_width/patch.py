from pathlib import Path
import sys
d=Path(__file__).resolve().parent
k={'eager':0,'delay':1,'broad':2,'reverse':2}[sys.argv[1]]
s=(d/'actual.rs').read_text()
if sys.argv[1]=='reverse':
    from reverse import reverse
    s=reverse(s)
Path('src/open/actual.rs').write_text(s)
p=Path('src/open.rs')
s=p.read_text()
def change(src,before,after):
 assert src.count(before)==1
 return src.replace(before,after)
a='pub struct OpenCellsOf<const FORCED: bool> {'
s=change(s,a,a+'\n    actual: actual::Reader,')
a='            let ran = self.open.try_run_with::<true, true>('
s=change(s,a,f'''            if !FORCED {{
                self.actual.run::<{k}>(recs,n as u32,p,out);
                return true;
            }}
'''+a)
p.write_text(s+'\nmod actual;\n')
