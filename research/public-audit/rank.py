"""Keep the common prefix in view long enough to see why order survives."""
import sys
from pathlib import Path
source=b'aba'
rows=sorted(source[i:]+source[:i] for i in range(3))
assert rows==[b'aab',b'aba',b'baa']
L=bytes(r[-1] for r in rows)
psi=sorted(range(len(L)),key=L.__getitem__)
assert psi==[1,2,0]
start=rows.index(source)
walk=[start]
for _ in range(3):walk.append(psi[walk[-1]])
assert walk==[1,2,0,1] and bytes(L[i] for i in walk[1:])==source
# Swapping the tied occurrences keeps the letter but changes the reconstructed text.
wrong=[2,1,0]
assert bytes(L[j] for j in [wrong[1],wrong[wrong[1]],wrong[wrong[wrong[1]]]])==b'aaa'
out=['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 688 292" role="img" aria-labelledby="ttl alt">',
     '<title id="ttl">Two copies of the same three rotations</title>',
     '<desc id="alt">A circle is a, a square is b. Move the first a to the end in the top two rows. The pairs ab and ba stay in order. Row zero goes to one, one goes to two.</desc>',
     '<rect width="688" height="292" rx="16" fill="#f6f5ef"/>']
for x,right in [(43,False),(435,True)]:
    for i,row in enumerate(rows):
        on=(row[-1 if right else 0]==97)
        y=62+84*i
        out.append(f'<g opacity="{1 if on else 0.30}">')
        if on:
            a=x+70*(not right)
            out.append(f'<rect x="{a+1}" y="{y-31}" width="138" height="62" rx="16" fill="#fff" stroke="#66717e" stroke-width="2.5"/>')
        for k,c in enumerate(row):
            u=x+35+70*k
            if c==97:
                out.append(f'<circle cx="{u}" cy="{y}" r="18" fill="#006969"/>')
                if on and k==(2 if right else 0):
                    out.append(f'<circle cx="{u}" cy="{y}" r="25" fill="none" stroke="#006969" stroke-width="2.5"/>')
            else:
                out.append(f'<rect x="{u-16}" y="{y-16}" width="32" height="32" rx="3" fill="#b74419"/>')
        out.append('</g>')
for i in range(2):
    j=psi[i]
    assert rows[i][1:]+rows[i][:1]==rows[j] and j-i==1
    y,z=62+84*i,62+84*j
    out.append(f'<path d="M270 {y} C331 {y} 357 {z} 416 {z} m-13 -10 13 10 -13 10" stroke="#263850" stroke-width="4" stroke-linejoin="round" stroke-linecap="round" fill="none"/>')
out.append('</svg>')
Path(sys.argv[1]).write_text('\n'.join(out)+'\n')
