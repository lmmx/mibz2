"""Produce the two overlapping windows from the fixture made by symbols.py."""
from pathlib import Path
import sys
data=Path(sys.argv[1]).read_bytes()
bits=''.join(f'{v:08b}' for v in data)
end=bits.rindex(f'{0x177245385090:048b}')
start=end-11
assert (start,end)==(1235,1246)
t=bits[start:start+18]
names=['00','01','10','110','111']
at=0
cuts=[]
for sym in (3,2,3,4):
    assert t.startswith(names[sym],at)
    cuts.append((at,len(names[sym])))
    at+=len(names[sym])
assert at==11
ink='#17354a'; green='#00695e'; paper='#fbfaf4'
amber='#ffc259';rust='#91410f';grey='#c4cfd3'
svg=['<svg xmlns="http://www.w3.org/2000/svg" width="1040" height="348" viewBox="0 0 1040 348" role="img" aria-labelledby="t d">',
'<title id="t">Ten bits in sight, eight used</title>',
'<desc id="d">Both lines show the same eighteen bits. One is dark, zero hollow. The first window covers positions zero through nine. Braces divide the first eight into groups of three, two and three. The second window begins at position eight. Its first two ones were already visible. A third one completes the end code. Seven bits of trailer are still untouched.</desc>',
f'<rect width="1040" height="348" rx="20" fill="{paper}"/>']
def rect(x,y,w,h,c,r=0,border='none',sw=0):
    svg.append(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" fill="{c}" stroke="{border}" stroke-width="{sw}"/>')
def path(d,c,w,extra=''):
    svg.append(f'<path fill="none" stroke="{c}" stroke-width="{w}" stroke-linejoin="round" stroke-linecap="round" d="{d}"{extra}/>')
def x(i):return 52+52*i
rect(x(8),19,104,305,amber,12)
for y,left,groups in [(45,0,cuts[:3]),(213,8,cuts[3:])]:
    rect(x(left)-6,y-10,532,82,'none',16,green,5)
    for i,v in enumerate(t):
        active=left<=i<left+10
        fg=ink if active else grey
        rect(x(i)+9,y+9,34,44,fg if v=='1' else paper,5,fg,4)
    for i,n in groups:
        path(f'M{x(i)+6} {y+89}v13h{52*n-12}v-13',green,5)
for i in (8,9):
    path(f'M{x(i)+26} 135v42m-9-9l9 9 9-9',rust,4)
svg.append('</svg>')
Path(sys.argv[2]).write_text('\n'.join(svg)+'\n')
print('Body from bit',start,'ten-bit windows',t[:10],t[8:],'consumed codes',*[t[i:i+n] for i,n in cuts])
