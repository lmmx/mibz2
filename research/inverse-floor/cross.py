from paidclock import read,report,median
names=['Dkeep','Side','Guard','OO','OP','CO','CP','FL','FP']
v=read('cross',9)
report(v,names,[(1,0),(2,0),(2,1),(3,1),(3,2),(4,3),(6,5),(5,3),(6,4),(6,3),(6,0),(7,5),(8,6),(8,7),(8,0)])
for w in (0,3):
    p=[]
    for i in range(1,16):
        y=[v[m,w,i][0] for m in range(9)]
        p.append([y[6]*y[3]/(y[4]*y[5]),y[3]-y[6],y[2]-y[3],y[6]-y[8],y[8]-y[0],y[2]-y[0]])
    print(w,'CP*OO/OP*CO, ms OO−CP Guard−OO CP−FP FP−Dkeep Guard−Dkeep')
    print(*(tuple(round(sorted(z)[i],5) for i in (7,3,11)) for z in zip(*p)))
