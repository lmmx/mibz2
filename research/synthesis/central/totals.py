import csv,sys
r=[{k:int(v) for k,v in x.items()}for x in csv.DictReader(open(sys.argv[1]))]
print('passes edits events joins visits words text pairs unit same program_bytes max_visit max_words max_spell max_width max_program')
for k in range(2,5):
 a=[x for x in r if x['k']==k]
 assert len(a)==431 and sum(x['output']for x in a)==209700196
 for x in a:x['program']=4*x['visits']+8*x['words']+x['text']
 print(k,*[sum(x[i]for x in a)for i in 'edits events joins visits words text pairs one same program'.split()],*[max(x[i]for x in a)for i in 'visits words text longest program'.split()])
