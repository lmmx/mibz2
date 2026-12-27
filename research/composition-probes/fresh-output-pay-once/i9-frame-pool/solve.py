# lines in millions, core-ms; HZ from the campaign's own conversion: 1 ms wall = 48.9 M cycles over ten workers
HZ=4.89 # M cycles per core-ms
L=lambda mb: mb/64
F=dict(r=L(-258.2),w=L(-363.1),fill=L(-171),pg=-5038,user=-66.31,sys=-21.16,gap=-.687,wall=-9.433)
P=dict(r=L(72.9),w=L(-98.2),fill=L(-158),pg=-4647,user=-8.61,sys=-12.86,gap=-.602,wall=-2.750)
A=dict(r=L(160),w=L(-25),fill=L(-133.65),pg=-950,user=9.6,sys=None,gap=None,wall=.56)
A24=dict(A,r=L(172))
for n,x in(('frames',F),('lazy',P),('A2',A)):
    print(n,'lines r %.2f M w %.2f M sum %.2f M fill %.2f'%(x['r'],x['w'],x['r']+x['w'],x['fill']))
    pg=x['pg']*0.24e-3
    print('  page price gives %.2f ms; left %.2f ms wall = %.1f M cycles'%(pg,x['wall']-pg,(x['wall']-pg)*48.9))
    lo=[x['r']*c for c in(8,15,22,32)]
    print('  reads at 8/15/22/32 cyc ms:',['%.2f'%(v/48.9) for v in lo],' fill at 8,15:',['%.2f'%(x['fill']*c/48.9) for c in(8,15)])
    if x['sys']: print('  sys us/fault %.2f, (sys/10+gap) us/page %.3f, whole %.3f'%(x['sys']/x['pg']*1e3,(x['sys']/10+x['gap'])/x['pg']*1e3,x['wall']/x['pg']*1e3))
import itertools
def det(m): 
    return m[0][0]*(m[1][1]*m[2][2]-m[1][2]*m[2][1])-m[0][1]*(m[1][0]*m[2][2]-m[1][2]*m[2][0])+m[0][2]*(m[1][0]*m[2][1]-m[1][1]*m[2][0])
def solve3(M,y):
    d=det(M);o=[]
    for j in range(3):
        N=[r[:] for r in M]
        for i in range(3): N[i][j]=y[i]
        o.append(det(N)/d)
    return o
def solve2(M,y):
    d=M[0][0]*M[1][1]-M[0][1]*M[1][0]
    return (y[0]*M[1][1]-M[0][1]*y[1])/d,(M[0][0]*y[1]-M[1][0]*y[0])/d
for tag,A_ in(('A2 +160',A),('A2 +172',A24)):
    y=[(x['wall']-x['pg']*.24e-3)*48.9 for x in(F,P,A_)]
    M=[[x['r'],x['w'],x['fill']] for x in(F,P,A_)]
    s=solve3(M,y); print(tag,'EXACT 3x3 (r,w,fill) cycles a line, wall less 0.24us pages: r %.1f w %.1f fill %.1f'%tuple(s))
    r,w=solve2([M[0][:2],M[1][:2]],y[:2]); print('  2x2 this run only, fill=0: r %.1f w %.1f -> predicts A2 %.2f ms (seen +0.56)'%(r,w,(r*A_['r']+w*A_['w'])/48.9+A_['pg']*.24e-3))
    # one-unknown each: 22/15 for reads and fill held, solve w for each
    for cr,cf in((22,15),(15,8),(22,0),(0,0),(32,15)):
        print('   hold read %d fill %d: write price needed F %.0f L %.0f A2 %.0f cycles'%((cr,cf)+tuple((yy-cr*m[0]-cf*m[2])/m[1] for yy,m in zip(y,M))))
print('user cycles: frames %.0f M, per read line %.0f, per line moved %.0f; lazy %.0f M; per block us F %.1f L %.1f'%(66.31*4.89,66.31*4.89/4.035,66.31*4.89/9.71,8.61*4.89,66310/932,8610/932))
print('x1->x4 exact 2x2: frames per-block part on x4 %.2f ms fixed %.2f; lazy %.2f, fixed %.2f'%tuple(v for a,b in((3.417,9.433),(1.356,2.750)) for v in((b-a)*4/3,a-(b-a)/3)))
print('traffic base GB/s',(1.3734+1.8345)/.1241,'frames',(1.1078+1.465)/.1167)
