# x1 totals of Open blocks from the cost map census (block-costs.tsv), for the price translation
import csv
p='/home/user/mibz2/research/cost-map/results/block-costs.tsv'
cols=['n','out_bytes','huff_syms','mtf_runs','m','strips','init_nodes','final_nodes','steps','self_close','bot_wins','top_wins','equal','zorich_batches','puts','put_bytes','bands','bands_short','bands_long','tour_len','spelled_len','long_spells','rle1_runs','rle1_extra_bytes']
tot={c:0 for c in cols}; nb=0
for r in csv.DictReader(open(p),delimiter='\t'):
    if r['is_open']!='1': continue
    nb+=1
    for c in cols: tot[c]+=int(float(r[c]))
print('open blocks',nb)
for c in cols: print(f'{c:16s}{tot[c]:>14,d}')
