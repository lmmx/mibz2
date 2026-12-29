"""Apply all staged changes to a disposable git index. No working tree or ref updates.

Optional argument is the path of an independently built candidate worktree.
If present, compare its index and all tracked files to the series, and
verify the rendered compressed fixtures and vector drawings.
"""
import ast,hashlib,re,os,subprocess,sys,tempfile
from pathlib import Path
A=Path(__file__).resolve().parent
R=A.parents[1]
base='cb1d3f1beb1ce35c269798c526f4488a40e6f488'
target='a5981fe9baaff77a07d93447174aba2fde43f8a5'
def git(*args,cwd=R,env=None):
    return subprocess.check_output(['git',*args],cwd=cwd,env=env).decode().strip()
series=sorted((A/'patches').glob('*.patch'))
assert [p.name.split('-')[0] for p in series]==[f'{i:02}' for i in range(1,17)]
print('Base',base)
with tempfile.TemporaryDirectory() as t:
    env=dict(os.environ,GIT_INDEX_FILE=t+'/index')
    git('read-tree',base,env=env)
    for p in series:
        git('apply','--cached','--whitespace=error-all',p,env=env)
        print(p.name,hashlib.sha256(p.read_bytes()).hexdigest(),git('write-tree',env=env))
    git('diff','--cached','--check',base,env=env)
    tree=git('write-tree',env=env)
    print(git('diff','--shortstat',base,tree))
    assert tree==target
    print('All 16 patches apply to the pinned tree, cumulative tree matches.')
    def py(path,rev):
        node=ast.parse(git('show',rev+':'+path))
        for n in ast.walk(node):
            if isinstance(n,(ast.Module,ast.FunctionDef,ast.AsyncFunctionDef,ast.ClassDef)) and ast.get_docstring(n,clean=False) is not None:
                del n.body[0]
        return ast.dump(node)
    for p in git('diff','--name-only',base,tree,'--','src','python').splitlines():
        if p.endswith('.rs'):
            diff=git('diff','--unified=0',base,tree,'--',p)
            for line in diff.splitlines():
                if line.startswith(('+','-')) and not line.startswith(('+++','---')):
                    assert line[1:].strip().startswith(('///','//!')),(p,line)
            print('Rust doc lines only',p)
        else:
            assert p.endswith(('.py','.pyi')) and py(p,base)==py(p,tree),p
            print('Python AST equal with docstrings removed',p)
if len(sys.argv)>1:
    w=Path(sys.argv[1]).resolve()
    assert git('rev-parse','HEAD',cwd=w)==base
    assert git('write-tree',cwd=w)==tree
    git('diff','--exit-code',cwd=w)
    print('Independent staged candidate tree matches, no unstaged changes.')
    for p in sorted((w/'docs/site/assets/examples').iterdir()):
        b=p.read_bytes()
        assert (w/'site/assets/examples'/p.name).read_bytes()==b
        assert (A/('figures' if p.suffix=='.svg' else 'evidence')/p.name).read_bytes()==b
        print('Patch, built site and evidence identical',p.name,len(b),hashlib.sha256(b).hexdigest())
    for p in ['stages','stages/huffman']:
        h=(w/'site'/p/'index.html').read_text()
        # The renderer deliberately preserves its HTML comments.
        visible=re.sub(r'<!--.*?-->', '', h, flags=re.S)
        assert 'stages:begin' not in visible and r'\nEach selector' not in h
        for needle in (['1,708,133','1,707,792','1,644,697','1,644,702'] if p=='stages'
                      else ['Reg::refill','lookahead.svg','abc.bz2','many-escapes.bz2','1,276','0.962','170,098']):
            assert needle in h,(p,needle)
        print(p,'rendered landmarks present')
