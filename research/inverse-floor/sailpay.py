from paidclock import read, report
names=['Dkeep','Side','Bit','Guard']
report(read('sailpay',4),names,[(1,0),(2,0),(3,0),(2,1),(3,1),(3,2)])
print("logical x1 arrays w/o common headers")
base=39103923+4*9039310+8*12029+8*(45167+431)+4*431
for k,bytes_,reads in [('Side',12*431,4),('Bit',4*22368,5),('Guard',24*22368,28)]:
    print(k,'arrays',base+bytes_,'payload if kept',0 if k=='Side' else 11707701,
          'control requested bytes incl headers',45167*16+2*22368*reads)
