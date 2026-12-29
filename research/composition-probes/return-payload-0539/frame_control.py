"""Read audited imports. No queue, remote writes, toolchain override or dispatch."""
from hashlib import sha256
import json, subprocess, io, tarfile
pin='87e6831d0f19cb8771e967ea0bfe27c31a081326'
control_base='b1ae85b5fc506e857441ca9871f6a59bf9b482ae'
evidence='e3e93784672f5234794cb7d0ad46a052e741d4a8'
def show(c,p):
    return subprocess.check_output(['git','show',c+':'+p])
def patch():
    b=show(pin,'research/composition-probes/frame-demand-i9/frames.patch')
    assert sha256(b).hexdigest()=='4ae19c92404f8d9482bccdd4dfe3ec8951e728dab002517f3fca83657ec06fbe'
    return b
def apply(tree,base):
    subprocess.run(['git','diff','--quiet',control_base,base,'--','src'],check=True)
    subprocess.run(['git','apply','--whitespace=nowarn','-'],input=patch(),cwd=tree,check=True)
if __name__=='__main__':
    receipt=json.loads(show(evidence,'receipts/bench-frame-demand-i9/20261229T102300Z-87e6831d0f19/evidence.json'))
    bundle=show(evidence,receipt['bundle'])
    assert sha256(bundle).hexdigest()==receipt['sha256']=='3442e3f0cab9a1ebb645b56423564832981d0b36530458efc86c3859e90db29f'
    with tarfile.open(fileobj=io.BytesIO(bundle)) as t:
        score=json.load(t.extractfile(receipt['run'].split('/')[1]+'/score.json'))
    assert score['verdict']==receipt['outcome']
    print(json.dumps(dict(control=pin,control_base=control_base,patch=sha256(patch()).hexdigest(),
                          evidence=evidence,receipt=receipt,archived_verdict=score['verdict'],
                          x4_ratios=score['ratios']['x4'],gate=score['gate']),indent=2))
