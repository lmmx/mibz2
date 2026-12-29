"""Rebuild the guard set from the repository and the original bench-data pin."""
import bz2,hashlib,subprocess,sys
from pathlib import Path
w=Path(sys.argv[1])
ship=Path("research/composition-probes/a6b-aos6fp-ship-i9/corpora")
pooled=Path("research/pooled-division/corpora")
paths={k:(ship if k in ('text','runs','pattern') else pooled)/(k+'.bz2') for k in ('text','random','records','runs','pattern')}
paths['onebyte']=Path('research/composition-probes/middle-workers-open/onebyte.bz2')
expected={
'text':'ef63d4698aefd577c00dd38396ddfcf7673e4f96835c69aafb953d785ae6d3ed',
'random':'69a37c69ea1a77c38127de16424fd6e779b42e264dd964a011141d1505695198',
'records':'616e54bd727b056d7ff6fedb2a13c9eb411f2c512cca52ac4a419c131b135c2b',
'runs':'24141e111ba46d81122e4186124595690944c27ee40f31cc7c4aca52efd451ec',
'pattern':'bc2b45e48ffe998c4bd21a1a1aa653e27a96f7db55fafe26a8296d14da4acfd3',
'onebyte':'fe83f12dd7b68f263d44f27080c7c21168eaca3ef9c5f54a73a061b262068bb8',
'h06':'0b33ed223416946cc086ec44be91cea7acc9a8afa1aa119670ea6d884bc7ee69',
}
def guard(name,data):
    h=hashlib.sha256(data).hexdigest()
    assert h==expected[name]
    want=bz2.decompress(data)
    assert subprocess.check_output(['lbzip2','-dc'],input=data)==want
    (w/(name+'.bz2')).write_bytes(data)
    (w/(name+'.ref')).write_bytes(want)
    print(name,h,len(data),hashlib.sha256(want).hexdigest(),len(want))
for name,p in paths.items():guard(name,p.read_bytes())
# 142 whole bzip2 blocks from the 14 Dec window, bit bounds and CRC
# from #4139 (58b4ce5b), verified against its frozen compressed hash.
obj='21f17ee6f953542e4b5af5fb3642739f47c90245:prefix/wikidata-20261214/c06.bin'
n,start,l=12582912,147976,100075896
z=int.from_bytes(subprocess.check_output(['git','cat-file','-p',obj])[:n],'big')
v=(z>>(8*n-start-l))&((1<<l)-1)
assert l%8==0
guard('h06',b'BZh9'+v.to_bytes(l//8,'big')+bytes.fromhex('17724538509084310fa9'))
