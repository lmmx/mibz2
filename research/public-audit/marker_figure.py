"""An unlabelled strip, one pixel per bit. Compare with markers.rs."""
from pathlib import Path
import sys
from tiny import b,stream,extra_marker,PI
x=extra_marker()
z,starts,payloads,end=stream([(x,x,8),(b'XXXX\xff',b'X'*259,20)])
bits=''.join(b(c,8) for c in z)
hits=[i for i in range(len(bits)) if bits.startswith(b(PI,48),i)]
assert hits==[32,461,1181] and starts==[32,1181] and end==1471
ink='#18334a';paper='#fafaf6';teal='#006960';gold='#fcbb59';dark='#954415'
off=46
WIDTH=len(bits)+2*off
svg=[f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {WIDTH} 415" width="{WIDTH}" height="415" role="img" aria-labelledby="ttl desc">',
'<title id="ttl">Three matches, two blocks</title>',
'<desc id="desc">The same 48 bits appear three times on the top strip. Two brackets below it extend from bit 32 to 1181, then to 1471. The middle match is inside the first bracket. Enlarged below, it splits into six eight-bit codes.</desc>',
f'<rect width="{WIDTH}" height="415" rx="21" fill="{paper}"/>']
def rect(x,y,w,h,colour,r=0):svg.append(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" fill="{colour}"/>')
def line(d,col=ink,w=4,dash=''):
    svg.append(f'<path d="{d}" fill="none" stroke="{col}" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round"{dash}/>')
rect(off,60,len(bits),58,'#c9d4da')
for a,z in zip(starts,[starts[1],end]):
    rect(off+a,60,z-a,58,'#add9cd')
    line(f'M{off+a+4} 139v20h{z-a-8}v-20',teal,7)
for i in hits:
    rect(off+i,60,48,58,gold)
    for j,c in enumerate(bits[i:i+48]):
        if c=='1':rect(off+i+j,60,1,58,ink)
    line(f'M{off+i-8} 44v-14h64v14',dark,6)
x=off+hits[1]
for a,z in ((x,130),(x+48,1414)):
    line(f'M{a} 121L{a} 197L{z} 272',dark,3,' stroke-dasharray="6 9"')
for i in range(6):
    x=130+219*i
    rect(x,286,188,84,gold,8)
    for j,c in enumerate(bits[hits[1]+i*8:hits[1]+(i+1)*8]):
        if c=='1':rect(x+6+22*j,292,22,72,ink)
    for t in range(1,8):
        line(f'M{x+6+t*22} 294v68',paper,2)
svg.append('</svg>')
Path(sys.argv[1]).write_text('\n'.join(svg)+'\n')
