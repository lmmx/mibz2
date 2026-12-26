import json,sys
r=json.load(open('ev-%s.json'%sys.argv[1])); part=sys.argv[2]
if 'c' in part:
  for c in r['cards']: print('##',c['name'],'\n M:',c['mechanism'],'\n R:',c['measured'],'\n V:',c['verdict'],'| C:',c['cause'],'\n O:',c.get('reopen'))
if 'f' in part: print('FACTS'); [print('-',f) for f in r['facts']]
if 'g' in part: print('GAPS'); [print('-',f) for f in r['gaps']]
