import json, sys, glob
fit = {53, 101, 137, 165}
print("| mode | theta | split | copies | per 1K visits | skipped/m | long skipped | cov of >=64B set | outside set | regs | walked/m | h mean | B/copy | copies >=64 B | reversed | bad | taken==m |")
for mode in ('text', 'lanes'):
    for th in (2, 4, 8, 16, 32, 64):
        rs = [json.loads(l) for l in open(f'c2_{mode}_t{th}.jsonl')]
        for name, sel in (('all8', lambda r: True), ('fit', lambda r: r['id'] in fit), ('held', lambda r: r['id'] not in fit)):
            R = [r for r in rs if sel(r)]
            S = lambda k: sum(r.get(k, 0) for r in R)
            m = S('m')
            ok = all(r.get('taken', r['m']) == r['m'] for r in R)
            print(f"| {mode} | {th} | {name} | {S('copies'):,} | {1000*S('copies')/m:.2f} | {S('skipped')/m:.3f} | {S('skipped_long'):,} | "
                  f"{S('skipped_in64')/S('in64'):.3f} | {S('skipped_out64')/S('skipped'):.3f} | {S('registrations'):,} | {S('walked')/m:.3f} | "
                  f"{S('skipped')/S('copies'):.1f} | {S('skipped_bytes')/S('copies'):.0f} | {S('copies_bytes_ge64')/S('copies'):.3f} | "
                  f"{S('copies_reversed')/S('copies'):.3f} | {S('bad_bytes')+S('bad_resume')} | {ok} |")
