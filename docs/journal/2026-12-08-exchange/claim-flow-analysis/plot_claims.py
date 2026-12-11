import subprocess as s, collections as c, datetime as d, tomllib
import matplotlib.pyplot as p
import matplotlib.dates as md
def git(*a):return s.check_output(['git',*a])
import argparse
from pathlib import Path
parser = argparse.ArgumentParser(description="Plot daily first-parent claim flows.")
parser.add_argument("--ref", default="origin/master")
parser.add_argument("--through", type=d.date.fromisoformat, help="Last UTC date to include")
parser.add_argument("--out", type=Path, default=Path("."))
parser.add_argument("--detail", action="store_true", help="Split the grouped view into six subject panels")
args = parser.parse_args()
if git("rev-parse", "--is-shallow-repository").strip() == b"true":
    parser.error("full Git history required; fetch --unshallow first")
rev = git("rev-parse", args.ref + "^{commit}").decode().strip()
tip_dt = d.datetime.fromtimestamp(int(git("show", "-s", "--format=%ct", rev)), d.timezone.utc)
end = args.through or tip_dt.date()
args.out.mkdir(parents=True, exist_ok=True)
raw=git('log','--reverse','--first-parent','--diff-merges=first-parent','--raw','--no-abbrev','--no-renames','--format=C %H %ct',rev,'--','frontier/claims').decode()
events=[]; blobs=set()
for line in raw.splitlines():
 if line.startswith('C '):
  _,sha,t=line.split(); events.append((d.datetime.fromtimestamp(int(t),d.timezone.utc).date(),[]))
 elif line.startswith(':'):
  meta,path=line.split('\t',1)
  if path.endswith('.toml'):
   old,new=meta.split()[2:4]; events[-1][1].append((path,old,new));blobs.update(z for z in (old,new) if int(z,16))
out=s.run(['git','cat-file','--batch'],input=('\n'.join(sorted(blobs))+'\n').encode(),capture_output=True,check=True).stdout
cache={}; kinds={}; i=0
while i<len(out):
 j=out.index(b'\n',i); h,_,n=out[i:j].decode().split(); n=int(n); card=tomllib.loads(out[j+1:j+1+n].decode()); cache[h]=(card['id'],card['status']); kinds[card['id']]=card['kind']; i=j+n+2
paths={}; dayby=c.defaultdict(c.Counter); prior={}; lastday=None
for day,changes in events:
 # Keep master order if a commit clock moves slightly backwards.
 day=max(day,lastday) if lastday else day;lastday=day
 touched=set()
 for path,old,new in changes:
  if int(old,16): assert paths.get(path)==cache[old],(path,old)
  if int(old,16): touched.add(cache[old][0])
  if int(new,16): paths[path]=cache[new];touched.add(cache[new][0])
  else: paths.pop(path,None)
 now=dict(paths.values())
 cnt=dayby[day]
 for id in touched:
  old=prior.get(id);new=now.get(id)
  if old is None and new is not None: cnt['birth']+=1
  if old in ('done','dropped') and new not in (None,'done','dropped'):cnt['reopen']+=1
  if new in ('done','dropped') and old not in ('done','dropped'):cnt['death']+=1
  if old not in (None,'done','dropped') and new is None:cnt['death']+=1
  if new in ('done','dropped') and old in ('done','dropped') and new!=old:cnt['terminal-switch']+=1
 prior=now
days=[]; day=min(dayby)
back=0; bs=[]; ds=[]; stock=[]
while day<=end:
 cnt=dayby[day]; add=cnt['birth']+cnt['reopen']; die=cnt['death']; back+=add-die
 days.append(day); bs.append(add); ds.append(die);stock.append(back);day+=d.timedelta(days=1)
if end >= lastday:
 assert back==sum(v not in ('done','dropped') for v in prior.values())
p.rcParams.update({'font.family':'DejaVu Sans','font.size':11})
bg='#fbfaf7'; ink='#1c2940'; muted='#475970'; bar='#dbe3f0'; green='#087966'; red='#ba431f'
fig,ax=p.subplots(figsize=(11.1,5.55),facecolor=bg);ax.set_facecolor(bg)
fig.subplots_adjust(left=.081,right=.94,top=.735,bottom=.20)
fig.text(.081,.902,'Claims added, closed and still standing',fontsize=24,weight='bold',color=ink)
fig.text(.081,.833,'mibz2 claim register on master · daily counts in UTC',fontsize=12,color=muted)
x=md.date2num(days)
st=ax.bar(x,stock,width=.77,color=bar,label='Standing backlog at day-end',zorder=2)
bi,=ax.plot(x,bs,color=green,lw=2.5,marker='o',ms=4.5,label='Added or reopened that day',zorder=4)
de,=ax.plot(x,ds,color=red,lw=2.5,marker='o',ms=4.5,label='Done or dropped that day',zorder=5)
for l in (bi,de): l.set_markeredgecolor(bg);l.set_markeredgewidth(.6)
ax.legend(handles=[bi,de,st],loc='lower left',bbox_to_anchor=(-.014,1.012),ncol=3,frameon=False,columnspacing=1.25)
ax.grid(axis='y',color='#d9dde3',lw=.65); ax.set_axisbelow(True)
ax.set_ylim(0,max(bs+ds+stock)*1.14);ax.set_xlim(x[0]-.57,x[-1]+.75)
ax.set_xticks(sorted(set(x[::max(1,(len(x)+7)//8)].tolist()+[x[-1]]))); ax.xaxis.set_major_formatter(md.DateFormatter('%d %b'))
ax.set_ylabel('Claims',color=muted);ax.tick_params(axis='both',length=0,pad=7,colors=muted)
ax.spines[['top','right','left']].set_visible(False);ax.spines['bottom'].set_color('#bec8d5')
ax.annotate(str(stock[-1]),(x[-1],stock[-1]),xytext=(0,6),textcoords='offset points',ha='center',color=ink,weight='bold')
fig.text(.081,.068,'Lines count transitions on master; bars count what remains. The final day may be partial.',fontsize=10,color=muted)
fig.savefig(args.out / 'claim-flows.png',dpi=180)

aggregate_stock=stock.copy()
import re
A='Decoder research & engineering'; B='Benchmarks & measurement'; C='Operations, release & documentation'
admin=set('adaptive-research-acquisition adopt-from-asoc-autom anticipatory-research-flow atlas-reader-shallow-clone blog-cards-cite-ledger brief-state-first brief-take-path-conflicts claims-match-state decentralised-problem-formation flux-equivalent-peer-custody investigation-pr-recovery lease-and-consolidation-freshness merged-hold-moved-head observatory-board parked-hold-moved-head precommit-actions preflight-check-only-workflows preflight-scope-alignment pulsed-flux regulatory-demand-projection release-swarm-scope release-tag-shallow-clone release-terminal-holds resume-released-pr-claim sensed-integration-head-card shipped-ledger swarm-quiet-state takeable-honours-live-holds unnumbered-squash-classification vm-i9-transfer-ledger'.split())
measurement=set('ab-station-ledger ab-throttle-counter-completeness bench-text-corpus-fixed bundle-pin-provenance ci-bench-open-route-arm ci-pattern-4t-arm-bias i9-clock-modes jcc-aligned-release-build preflight-pinned-text release-0-5-24-history station-balance-aligned text-knee-i9 warm-paired-oracle-k1'.split())
def broad_group(i):
 k=kinds[i]
 if i in measurement or k=='run' or re.search(r'-i9-run$',i):return B
 if i in admin or k in ('ops','decision','write','review','blog') or re.match(r'(bootstrap-|consolidation-|coop-|cooperative-|delta-reading-|finish-review-|frontier-|orphaned-pr-|pressure-relief-|pulse-|prove-frontier-|queue-sensor-|recovery-|take-review-|workstation-)',i):return C
 return A
RESEARCH = 'Decoder research & proofs'
BUILD = 'Decoder implementation & API'
OPS = 'Swarm & workstation operations'
RELEASE = 'Release preparation & publication'
DOCS = 'Writing & documentation'
groups = (RESEARCH, BUILD, B, OPS, RELEASE, DOCS) if args.detail else (A, B, C)

def group(i):
    broad = broad_group(i)
    if not args.detail:
        return broad
    if i == 'release-swarm-scope' or i in {'release-tag-shallow-clone', 'release-terminal-holds'}:
        return OPS  # release-specific machinery, not a publication obligation
    if i.startswith(('release-', 'pre-release-', 'preflight-')) or i in {
        'significant-release-initiation', 'ship-completion-pressure', 'shipped-ledger',
    }:
        return RELEASE
    if i == 'stabilise-read-block':
        return BUILD
    if i in {'autonomous-swarm-article-draft', 'correspondence-kinds'} or kinds[i] == 'blog':
        return DOCS
    if kinds[i] == 'write' and i not in measurement:
        return OPS if i == 'migrate-rules' else DOCS
    if broad == A:
        return RESEARCH if kinds[i] in {'probe','explore','synthesise'} else BUILD
    return OPS if broad == C else broad

paths={}; prior={}; lastday=None; flow=c.defaultdict(c.Counter)
for day,changes in events:
 day=max(day,lastday) if lastday else day;lastday=day
 touched=set()
 for path,old,new in changes:
  if int(old,16): assert paths.get(path)==cache[old];touched.add(cache[old][0])
  if int(new,16):paths[path]=cache[new];touched.add(cache[new][0])
  else: paths.pop(path,None)
 now=dict(paths.values())
 for i in touched:
  old=prior.get(i);new=now.get(i); g=group(i)
  if old is None and new is not None or old in ('done','dropped') and new not in (None,'done','dropped'):flow[day][g,'in']+=1
  if new in ('done','dropped') and old not in ('done','dropped') or old not in (None,'done','dropped') and new is None:flow[day][g,'out']+=1
 prior=now
import csv
from matplotlib.lines import Line2D
from matplotlib.patches import Patch
bg='#fbfaf7'; ink='#1c2940'; muted='#475970'; bar='#dbe3f0'; green='#087966'; red='#ba431f'
p.rcParams.update({'font.family':'DejaVu Sans','font.size':11})
first=min(t for t,_ in events); days=[first+d.timedelta(days=i) for i in range((end-first).days+1)]; x=md.date2num(days)
fig,axes=p.subplots(len(groups),1,sharex=True,figsize=(10.8,13.1 if args.detail else 8.3),facecolor=bg)
fig.subplots_adjust(left=.09,right=.955,top=.80 if args.detail else .79,bottom=.08 if args.detail else .115,hspace=.52)
fig.text(.09,.938,'Claim births, closures and backlog by type',fontsize=23,weight='bold',color=ink)
fig.text(.09,.893,'mibz2 master · daily UTC counts · same dates, separate scales',fontsize=12,color=muted)
fig.legend(handles=[Line2D([],[],color=green,lw=2.3,marker='o',label='Added / reopened'),Line2D([],[],color=red,lw=2.3,marker='o',label='Done / dropped'),Patch(color=bar,label='Standing backlog')],loc='upper left',bbox_to_anchor=(.081,.868),ncol=3,frameon=False)
counts={}
csv_rows=[]
for g,ax in zip(groups,axes):
 ins=[flow[t][g,'in'] for t in days]; outs=[flow[t][g,'out'] for t in days]; stock=[];n=0
 for a,b in zip(ins,outs): n+=a-b;stock.append(n)
 if end >= lastday:
  assert n==sum(group(i)==g and v not in ('done','dropped') for i,v in prior.items())
 counts[g]=n
 csv_rows.extend(zip(days, [g]*len(days), ins, outs, stock))
 ax.set_facecolor(bg); ax.set_title(g,loc='left',weight='bold',color=ink,fontsize=13,pad=8)
 ax.bar(x,stock,width=.76,color=bar,zorder=2)
 for y,col in [(ins,green),(outs,red)]:ax.plot(x,y,color=col,lw=2.25,marker='o',ms=4.2,markeredgecolor=bg,markeredgewidth=.55,zorder=4)
 ax.annotate(str(n),(x[-1],n),xytext=(0,4),textcoords='offset points',ha='center',weight='bold',color=ink)
 ax.set_ylim(0,max(ins+outs+stock)*1.24);ax.set_xlim(x[0]-.59,x[-1]+.64)
 ax.yaxis.set_major_locator(p.matplotlib.ticker.MaxNLocator(4,integer=True)); ax.set_axisbelow(True);ax.grid(axis='y',color='#d9dde3',lw=.65)
 ax.spines[['top','right','left']].set_visible(False);ax.spines['bottom'].set_color('#bec8d5')
 ax.tick_params(axis='both',length=0,pad=6,colors=muted);ax.set_ylabel('Claims',color=muted)
assert [sum(row[4] for row in csv_rows if row[0] == day) for day in days] == aggregate_stock
with (args.out / ('daily-counts-detailed.csv' if args.detail else 'daily-counts.csv')).open('w', newline='') as f:
 w=csv.writer(f); w.writerow(['date_utc','group','added_or_reopened','closed_or_removed','outstanding']); w.writerows(csv_rows)
with (args.out / ('classification-detailed.csv' if args.detail else 'classification.csv')).open('w', newline='') as f:
 w=csv.writer(f); w.writerow(['claim_id','stored_kind','group']); w.writerows((i,kinds[i],group(i)) for i in sorted(kinds))
axes[-1].set_xticks(sorted(set(x[::max(1,(len(x)+7)//8)].tolist()+[x[-1]])));axes[-1].xaxis.set_major_formatter(md.DateFormatter('%d %b'))
fig.text(.09,.044,'Grouped by what the card does, not just its label. Seat leases are excluded. The final day may be partial.',fontsize=9.5,color=muted)
fig.savefig(args.out / ('claim-flows-detailed.png' if args.detail else 'claim-flows-by-type.png'),dpi=175)
