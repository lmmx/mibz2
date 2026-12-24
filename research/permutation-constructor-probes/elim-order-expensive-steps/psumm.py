import csv, sys
r=list(csv.DictReader(open(sys.argv[1]),delimiter='\t'))
S=lambda k: sum(float(x[k]) for x in r)
print('steps %d pairs %d main_steps %d (%.3f of shipped + pairs %.3f)'%(S('steps'),S('pairs'),S('main_steps'),S('main_steps')/S('steps'),(S('main_steps')+S('pairs'))/S('steps')))
b=S('bm8_ns')
for k in ['bm8_ns','detect_ns','contract_ns','main_ns','total_ns']: print('%-12s %7.2f ms  %.3f'%(k,S(k)/1e6,S(k)/b))
