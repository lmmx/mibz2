import csv,sys
r=list(csv.DictReader(open(sys.argv[1])))
for k in 'JIRM':
 v=[{f:int(x)for f,x in a.items()if f!='k'}for a in r if a['k']==k]
 assert [x['i']for x in v]==list(range(431))
 if k=='J':print('policy',*list(v[0])[1:])
 print(k,*[(max if f in ('peak','maxUse','maxLive')else sum)(x[f]for x in v)for f in list(v[0])[1:]])
