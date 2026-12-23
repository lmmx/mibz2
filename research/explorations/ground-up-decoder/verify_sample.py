import bz
from census2 import load
ok=tot=0
for path,pick in [('/home/user/mibz2/corpora/wikidata.bz2',range(0,230,23)),
                  ('/tmp/claude-0/s/981742047983/scratchpad/dist/c00.bin',[10,100,200,300]),
                  ('/tmp/claude-0/s/981742047983/scratchpad/dist/c07.bin',[10,100,200,300])]:
    data,bl,sel=load(path,pick)
    for i in sel:
        b=bz.decode_block(data,bl[i]); out,_=bz.inv_bwt(b['L'],b['orig'])
        good=bz.crc32_bz(bz.rle1_expand(bytes(out)))==b['crc']; ok+=good; tot+=1
print('CRC verified',ok,'of',tot,'sampled blocks')
