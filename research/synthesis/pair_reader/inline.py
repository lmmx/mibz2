"""Replace the hot closure with an ordinary loop in the scratch copy."""
from pathlib import Path
p=Path('src/open/pairs.rs')
s=p.read_text()
a=s.index('            let mut emit =')
b=s.index('                let v = labels',a)
c=s.index('\n            };',b)
d=s.index('\n        }\n        assert_eq!(off, n)',c)
s=s[:a]+'''            let first=self.anchors[i];
            let mut prev=(first/M)*U;
            // Include the seed at the start and exclude the next seed.
            let (_,ids)=self.tape[i].split_last().unwrap();
            for low in std::iter::once(first as u16).chain(ids.iter().copied()){
                let x=step(prev,low);
                prev=low as usize;
'''+s[b:c]+'''
            }'''+s[d:]
p.write_text(s)
