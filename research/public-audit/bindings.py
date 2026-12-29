"""Inspect the installed public wheel in a venv. Compare valid one-stream handoffs to the stdlib."""
import ast
import bz2
import csv
import importlib.metadata
import inspect
import io
from pathlib import Path
import platform
import sys

import mibz2
A=Path(__file__).resolve().parent
src=A.parents[1]/'python/mibz2'
pkg=Path(mibz2.__file__).parent
assert 'site-packages' in pkg.parts
assert importlib.metadata.version('mibz2')=='0.5.39'
print('Distribution',importlib.metadata.version('mibz2'),platform.python_implementation(),platform.python_version(),platform.machine())
for p in ('__init__.py','_mibz2.pyi','py.typed'):
    assert (pkg/p).read_bytes()==(src/p).read_bytes()
print('Wheel Python, stub and marker identical to entry tree')
print('Public names',mibz2.__all__)
with (A/'inventory/rendered-python.tsv').open('w') as f:
    w=csv.writer(f,delimiter='\t',lineterminator='\n')
    w.writerow(['name','signature','own_docstring','source'])
    for root in mibz2.__all__:
        obj=getattr(mibz2,root)
        def emit(name,m):
            try:sig=str(inspect.signature(m))
            except (ValueError,TypeError):sig=''
            doc=' '.join((m.__doc__ or '').split())
            if isinstance(m,property):m=m.fget
            try:
                loc='python/mibz2/__init__.py#L'+str(inspect.getsourcelines(m)[1])
            except (TypeError,OSError):loc='src/python.rs'
            w.writerow((name,sig,doc,loc))
        emit(root,obj)
        if inspect.isclass(obj):
            for name,m in vars(obj).items():
                if name[:1]!='_' or name in ('__init__','__iter__','__next__'):
                    emit(root+'.'+name,m)
plain = b'one\ntwo\n'*400
data = bz2.compress(plain)
more = bz2.compress(b'after')
def tested(fn):
    try:
        v=fn()
        return repr((type(v).__name__,len(v))) if hasattr(v,'__len__') else repr(v)
    except Exception as e:return type(e).__name__
for make in (bytes,bytearray,memoryview):
    print(make.__name__,'whole, incremental, stdlib incremental',
          tested(lambda:mibz2.decompress(make(data))),
          *(tested(lambda:c().decompress(make(data))) for c in (mibz2.BZ2Decompressor,bz2.BZ2Decompressor)))
for n in (None,0,1,2,-1):
    print('threads',n,tested(lambda:mibz2.decompress(data,n)))
def in_context(mode):
    with mibz2.open(io.BytesIO(data),mode,threads=1) as r:
        return r.read()
for mode in ('r','rb','rt','wb'):
    print(mode,'in context, temporary',tested(lambda:in_context(mode)),tested(lambda:mibz2.open(io.BytesIO(data),mode,threads=1).read()))
for n in (1,2):
    with mibz2.open(io.BytesIO(data+more),'rb',threads=n) as r:
        v=[r.raw.verified]; out=r.read(1);v.append(r.raw.verified)
        out+=r.read();v.append(r.raw.verified)
        assert out==plain+b'after'
        print('reader verified, start, one byte, all',n,v)

def step(c,prefix,limit):
    d=c()
    v=d.decompress(prefix,limit)
    return len(v),d.eof,d.needs_input,len(d.unused_data)
for limit in (-1,0,1,len(plain),len(plain)+1):
    diff=[]
    for end in range(len(data)+len(more)+1):
        prefix=(data+more)[:end]
        left=step(mibz2.BZ2Decompressor,prefix,limit)
        right=step(bz2.BZ2Decompressor,prefix,limit)
        if left!=right:diff.append((end,left,right))
    print('max_length',limit,'prefixes',len(data+more)+1,'handoff differences',len(diff),'first',diff[:1])
for c in (mibz2.BZ2Decompressor,bz2.BZ2Decompressor):
    d=c();a=d.decompress(data+more,1)
    assert a+d.decompress(b'')==plain
    assert d.eof and not d.needs_input and d.unused_data==more
    print(c.__module__,'extra call',tested(lambda:d.decompress(b'')))
if len(sys.argv)>1:
    # Compare executable AST with documentation constants and locations removed.
    class Strip(ast.NodeTransformer):
        def generic_visit(self,node):
            if isinstance(node,(ast.ClassDef,ast.FunctionDef,ast.Module)) and ast.get_docstring(node)!=None:
                del node.body[0]
            return super().generic_visit(node)
    def skeleton(p):return ast.dump(Strip().visit(ast.parse(p.read_text())),include_attributes=False)
    for p in ('__init__.py','_mibz2.pyi'):
        assert skeleton(src/p)==skeleton(Path(sys.argv[1])/'python/mibz2'/p),p
    print('Candidate Python and stub AST equal after stripping docstrings')
