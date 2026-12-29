"""What cargo doc actually exposed (pinned compiler, default features, Linux).

Pass .../doc/mibz2, optionally also the candidate's .../doc/mibz2.
Requires lxml. Include inherent/trait entries but filter out standard blanket methods.
"""
import csv
from pathlib import Path
import re
import sys
from lxml import html

A = Path(__file__).resolve().parent
def clean(n):
    if isinstance(n,list):
        return ' '.join(clean(x) for x in n)
    return ' '.join(n.text_content().replace('\u200b','').split()).strip()
def src(n):
    h = n.xpath('.//a[contains(@class,"src")]/@href')
    if not h:return ''
    return re.sub(r'^.*?src/mibz2/(.*)\.html#(\d+)(?:-(\d+))?$',lambda m:'src/'+m[1]+'#L'+m[2]+('-L'+m[3] if m[3] else ''),h[0])
def docs(root):
    for f in sorted(root.rglob('*.html')):
        if f.name=='all.html':continue
        page=f.relative_to(root).as_posix()
        h=html.parse(str(f))
        body=h.xpath('//*[@id="main-content"]')
        if not body:continue # re-export redirects
        body=body[0]
        item_src=src(body.xpath('.//*[@class="main-heading"]')[0])
        yield (page,item_src,clean(body.xpath('./pre[contains(@class,"item-decl")]')),
               clean(body.xpath('./details[contains(@class,"top-doc")]/div[@class="docblock"]')))
        for sec in body.xpath('.//section[@id] | .//span[starts-with(@id,"structfield.")]'):
            ident=sec.get('id')
            if '.' not in ident and not ident.startswith('impl-'):continue
            if sec.xpath('ancestor::*[@id="blanket-implementations-list" or @id="synthetic-implementations-list"]'):continue
            loc=src(sec)
            if loc and not loc.startswith('src/'):continue
            sig=clean(sec.xpath('./*[contains(@class,"code-header")] | ./code'))
            if not sig:continue
            text=sec.xpath('./following-sibling::*[1][@class="docblock"] | ./parent::summary/following-sibling::*[1][@class="docblock"]')
            yield (page+'#'+ident,loc or item_src,sig,clean(text))

def gather(p):
    out=list(docs(Path(p)))
    assert len({i[0] for i in out})==len(out)
    return out
ship=gather(sys.argv[1])
with (A/'inventory/rendered-rust.tsv').open('w') as f:
    w=csv.writer(f,delimiter='\t',lineterminator='\n')
    w.writerow(['public_path','source','declaration','documentation'])
    w.writerows(ship)
print('Rendered crate items and members',len(ship),'with documentation',sum(bool(x[3]) for x in ship))
if len(sys.argv)>2:
    new=gather(sys.argv[2])
    assert [(p,s) for p,l,s,d in ship]==[(p,s) for p,l,s,d in new]
    print('Candidate declarations equal. Changed docs:')
    for (p,l,s,d),n in zip(ship,new):
        if n[3]!=d: print(p,l)
