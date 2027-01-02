# most favourable end of every campaign price, against the near end of each interval; wall ms on x4
def m(l,c): return l*c/48.9
for n,pg,r,fill,hi,pt in(('frames',5038,-4.03,2.67,-9.06,-9.433),('lazy',4647,1.14,2.47,-2.318,-2.750)):
    best=pg*.30e-3 - m(r,32 if r<0 else 8) + m(fill,19)
    mid=pg*.24e-3 - m(r,15)+m(fill,8)-(.4 if n=='frames' else 0)
    a2=pg*.24e-3 - m(r,22)+m(fill,15)
    print(n,'campaign centre %.2f | A2 centres 22/15 %.2f | every price at friendly end %.2f | measured %.2f, near end %.2f'%(mid,a2,best,-pt,-hi))
print('read price frames alone needs, page .24, fill 15: %.0f cycles'%((9.433-1.209-.819)*48.9/4.03))
print('per block lines: F read %.0f write %.0f; L read %.0f write %.0f'%tuple(x*1e6/64/932 for x in(258.2,363.1,72.9,98.2)))
b=(1373.4-220-94)/64*1e6/932/1e6
print('refetched scratch a block, base about %.0f; frames remove %.0f%%'%(b*1e6,4329/(b*1e6)*100))
print('scratch pages base',219342-204786,'F left',214304-204786,'L left',214695-204786)
print('output-side user per simulated line x4 %.0f..%.0f, h06 %.0f cycles (136 blocks)'%(66310/932*4890/5465,66310/932*4890/4751,32595/136*4890/17169))
