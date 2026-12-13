"""Rebuild bench/wikidata.json by framing whole bit intervals. Only for the pinned files."""
import bz2,hashlib,json,sys,re
from pathlib import Path
def bits(x,n):return format(x,'0%db'%n)
def check(data,sha):
    assert hashlib.sha256(data).hexdigest()==sha
    return data
def corpus(spec,base):
    B,E=bits(0x314159265359,48),bits(0x177245385090,48)
    for w in spec["windows"]:
        data=check((base/spec["windows_dir"]/(w["name"]+".bin")).read_bytes(),w["sha256"])
        b=bits(int.from_bytes(data,"big"),len(data)*8)
        marks=list(re.finditer(B+"|"+E,b))
        parts=[]; crc=0
        for m,n in zip(marks,marks[1:]):
            if m.group()==B:
                parts.append(b[m.start():n.start()])
                crc=((crc<<1)&0xffffffff)^(crc>>31)^int(parts[-1][48:80],2)
        assert len(parts)==w["blocks"]
        body="".join(parts)+E+bits(crc,32)
        body+="0"*(-len(body)%8)
        stream=b"BZh9"+int(body,2).to_bytes(len(body)//8,'big')
        assert len(bz2.decompress(stream))==w['decoded_bytes']
        yield stream
if __name__=='__main__':
    spec=json.loads(Path(sys.argv[1]).read_text())
    data=check(b''.join(corpus(spec,Path(sys.argv[2]))),spec['corpus_sha256'])
    Path(sys.argv[3]).write_bytes(data)
    print(len(data),hashlib.sha256(data).hexdigest())
