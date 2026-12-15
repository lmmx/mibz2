"""Compare dispatch and worker counts. All modes run the same resident reader."""
from pathlib import Path
import sys
s=Path('shoot.py').read_text()
s=s.replace("assert source.count",'''i=source.index('    let mut r = if threads == 10')
j=source.index('    let (mut bytes',i)
source=source[:i]+"""    let mut r=if m==0{
        BzReader::parallel_in_memory(input,threads)
    }else{
        BzReader::parallel_in_memory_as(input,threads,Some(m))
    };
    assert_eq!(r.parallel_decoder().is_none(),m!=0);
"""+source[j:]
assert source.count''')
exec(s)
