"""A two-panel wordless derivation from the film's ordinary permutation."""
from pathlib import Path
import sys
s=b'a banana, a banana, a banana!!!!\x02'
L=bytes(r[-1] for r in sorted(s[i:]+s[:i] for i in range(len(s))))
q=sorted(range(len(L)),key=L.__getitem__)
y=lambda i: 28+13*(i-15)
out=['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 728 278" role="img" aria-labelledby="ttl desc">',
     '<title id="ttl">The same six paths before and after a join</title>',
     '<desc id="desc">From rows 18 to 23, move down nine rows, then up twelve. The joined paths on the right go up three. Each now carries both the circle and the square.</desc>',
     '<rect width="728" height="278" fill="#f6f5ef" rx="14"/>']
def line(x,i,z,j,col,width):
    out.append(f'<path d="M{x} {y(i)} L{z} {y(j)}" fill="none" stroke="{col}" stroke-width="{width}" stroke-linecap="round"/>')
def unit(x,h,square):
    if square:out.append(f'<rect x="{x-4}" y="{h-4}" width="8" height="8" fill="#b74419" stroke="#fff"/>')
    else:out.append(f'<circle cx="{x}" cy="{h}" r="4.5" fill="#006969" stroke="#fff"/>')
for a in [32,170,308,420,696]:
    for i in range(15,33): line(a-4,i,a+4,i,'#c8c9c3',2)
for i in range(18,24):
    j=q[i]; k=q[j]
    assert j==i+9 and k==i-3 and bytes([L[j],L[k]])==b'an'
    for x,r,z,t,c in [(32,i,170,j,'#007876'),(170,j,308,k,'#b74419'),(420,i,696,k,'#273952')]:
        line(x,r,z,t,c,2.3)
        out.append(f'<circle cx="{x}" cy="{y(r)}" r="3.6" fill="{c}"/>')
        if z!=170:out.append(f'<path d="M{z-5} {y(t)-5} l9 5 -9 5 z" fill="{c}"/>')
    unit(101,(y(i)+y(j))/2,False)
    unit(239,(y(j)+y(k))/2,True)
    unit(552,(y(i)+y(k))/2+1,False)
    unit(564,(y(i)+y(k))/2-1,True)
out.append('<path d="M350 139h28m-9-9 9 9-9 9" fill="none" stroke="#273952" stroke-width="3"/></svg>')
Path(sys.argv[1]).write_text('\n'.join(out)+'\n')
