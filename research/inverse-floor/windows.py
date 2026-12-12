import hashlib,json,re,bz2,pathlib as p
spec=json.load(open('bench/wikidata.json'))
magic=f'{0x314159265359:048b}'
end=f'{0x177245385090:048b}'
buf=b''
for window in spec['windows']:
 data=p.Path(spec['windows_dir'],window['name']+'.bin').read_bytes()
 assert hashlib.sha256(data).hexdigest()==window['sha256']
 bits=bin(int.from_bytes(b'\1'+data,'big'))[3:]
 positions=list(re.finditer(magic+'|'+end,bits))
 crc=0
 blocks=[]
 for m,n in zip(positions,positions[1:]):
  if m.group()==magic:
   block=bits[m.start():n.start()]
   blocks.append(block)
   crc=((crc<<1)&0xffffffff)^(crc>>31)^int(block[48:80],2)
 assert len(blocks)==window['blocks']
 out=''.join(blocks)+end+f'{crc:032b}'
 out+='0'*(-len(out)%8)
 buf+=b'BZh9'+int(out,2).to_bytes(len(out)//8,'big')
assert hashlib.sha256(buf).hexdigest()==spec['corpus_sha256']
p.Path('corpora').mkdir(exist_ok=True)
p.Path('corpora/wikidata.bz2').write_bytes(buf)
plain=bz2.decompress(buf)
assert len(plain)==spec['decoded_bytes']
p.Path('/tmp/wiki.raw').write_bytes(plain)
