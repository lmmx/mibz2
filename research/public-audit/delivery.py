"""Read a directory of deployed responses, never use a local build as a deployment.
Pass the directory containing sitemap.xml with each directory URL saved as index.html.
"""
import collections, csv, hashlib, posixpath, re, sys
from pathlib import Path
from urllib.parse import unquote, urljoin, urlsplit
from xml.etree import ElementTree
from lxml import html
A=Path(__file__).resolve().parent
repo=A.parents[1]
site=Path(sys.argv[1])
web='https://lmmx.github.io/mibz2/'
def make(name,cols):
    out=(A/'inventory'/name).open('w')
    w=csv.writer(out,delimiter='\t',lineterminator='\n')
    w.writerow(cols.split())
    return w.writerow
def norm(s):return ' '.join(s.split())
def text(n):return norm(n.text_content())
def sha(s):return hashlib.sha256(s).hexdigest()
def cname(n,k):return k in (n.get('class') or '').split()
page=make('deployment.tsv','url source revision html_sha256 article_text_sha256 ids internal outbound media')
dynamic=make('delivered-text.tsv','url target kind text')
media=make('delivered-media.tsv','url target kind path description')
link=make('delivered-links.tsv','url target text href')
parts=make('internal-link-review.tsv','url target fragment kind')
urls=[x.text for x in ElementTree.parse(site/'sitemap.xml').iter() if x.tag.endswith('loc')]
ids={}; links=[];rev=collections.Counter()
for url in sorted(urls):
    name=url.removeprefix(web)
    assert name!=url and '..' not in name
    p=site/name/'index.html'
    data=p.read_bytes()
    inp=name.removesuffix('/')+'.md'
    folder=repo/'docs/site'
    if not (folder/inp).is_file():inp=name+'index.md'
    src='docs/site/'+inp
    if name=='background/bibliography/':src='docs/journal/bibliography.toml'
    doc=html.fromstring(data.decode())
    versions=set(re.findall(r'\?v=([0-9a-f]{12})',data.decode()))
    assert len(versions)==1
    v=versions.pop()
    rev[v]+=1
    ids[url]=set(doc.xpath('//*[@id]/@id'))
    article=doc.xpath('//article[contains(@class,"md-content")]')[0]
    i=o=m=0
    target=''
    for elem in article.iter():
        if not isinstance(elem.tag,str):continue
        if elem.tag in ('h1','h2','h3','h4','h5','h6'):target=elem.get('id','')
        if elem.tag=='a' and elem.get('href') and not cname(elem,'headerlink'):
            h=urljoin(url,elem.get('href'))
            if h.startswith(web):
                i+=1
                links.append((url,h))
            else:o+=1
            link((url,target,text(elem),h))
        if elem.tag in ('img','svg','video','canvas','audio','source','track','iframe','object'):
            m+=1
            d=elem.get('alt') or elem.get('aria-label') or text(elem)
            media((url,target,elem.tag,elem.get('src') or elem.get('data',''),d))
        # Generated sections and labels that source-only indexing misses.
        if (name in ('reference/api/mibz2/','background/bibliography/','benchmarks/alternatives/','benchmarks/history/')
            or elem.tag in ('button','figcaption','option','summary','label')):
            if elem.tag in ('p','li','dt','dd','tr','pre','button','option','summary','label','h2','h3','figcaption') and text(elem):
                dynamic((url,target,elem.tag,text(elem)))
    page((url,src,v,sha(data),sha(text(article).encode()),len(ids[url]),i,o,m))
lean=make('rendered-lean.tsv','page anchor source kind signature documentation')
for p in sorted((site/'lean').rglob('*.html')):
    url=web+p.relative_to(site).as_posix()
    doc=html.fromstring(p.read_text())
    ids[url]=set(doc.xpath('//*[@id]/@id'))
    for decl in doc.xpath('//div[@class="decl"][@id]'):
        def fld(k):return ' '.join(map(text,decl.xpath('.//div[@class="'+k+'"]')))
        gh=decl.xpath('.//div[@class="gh_link"]/a/@href')
        kind=decl.xpath('.//span[@class="decl_kind"]')
        lean((url,decl.get('id'),gh[0] if gh else '',text(kind[0]) if kind else '',fld('decl_header'),fld('docstring')))
print('Lean HTML files',len(ids)-len(urls))
issues=collections.Counter()
for url,h in links:
    u=urlsplit(h)
    base=web+u.path.removeprefix('/mibz2/')
    if base.endswith('index.html'):base=base[:-10]
    attr=unquote(u.fragment)
    kind=''
    if base in ids:
        if attr and attr not in ids[base]:kind='unresolved-fragment'
    elif base.endswith('/'):kind='outside-sitemap'
    elif base.startswith(web+'lean/'):kind='Lean'
    elif not (repo/'docs/site'/unquote(base.removeprefix(web))).is_file():kind='other-target'
    if kind:
        issues[kind]+=1
        parts((url,base,attr,kind))
print('Manifest',len(urls),rev,'article links within site',len(links),'review rows',issues)
print('Sitemap SHA256',sha((site/'sitemap.xml').read_bytes()))
for s in ['llms.txt','llms-full.txt','rustdoc-root.html','assets/bench-history.json','assets/alternatives.json','assets/film/narration.vtt']:
    print(s,sha((site/s).read_bytes()))
