import subprocess,re
def fn(b,name):
    nm=subprocess.run(['nm','-S',b],capture_output=True,text=True).stdout
    l=[x for x in nm.splitlines() if x.endswith(name)][0].split()
    a,n=int(l[0],16),int(l[1],16)
    d=subprocess.run(['objdump','-d','-M','intel',f'--start-address={a}',f'--stop-address={a+n}',b],capture_output=True,text=True).stdout.splitlines()
    out=[]
    for x in d:
        m=re.match(r'\s+([0-9a-f]+):\t([0-9a-f ]+)\t?(.*)',x)
        if m: out.append((int(m[1],16),len(m[2].split()),m[3].strip()))
    # join continuation lines
    r=[]
    for ip,n_,t in out:
        if not t and r: r[-1][1]+=n_
        else: r.append([ip,n_,t])
    return a,n,r
D='/home/user/mibz2/target/cfe-join-meter/bin/FIN/plain'; J='jt/tJ/release/examples/ab'
for f in ('HERE_turns','HERE_goal','HERE_lane_one'):
    res={}
    for k,b in (('D',D),('J',J)):
        a,n,r=fn(b,f)
        # main loop: from its top (the target of the last backward jump to the lowest address)
        nn=[x for x in r if 'nop' in x[2] or x[2].startswith('xchg   ax,ax')]
        cross=[]
        i=0
        while i<len(r):
            ip,l,t=r[i]
            st=ip
            if re.match(r'(cs |ds )*(j\w+|call|ret)',t):
                if i and re.match(r'(add|cmp|test|sub|and|dec|inc)',r[i-1][2]) and not t.startswith(('jmp','call','ret')): st=r[i-1][0]
                if st>>5 != (ip+l-1)>>5 or (ip+l)%32==0: cross.append((hex(ip-a),t))
            i+=1
        res[k]=(n,len(r),len(nn),cross)
        print(f,k,'bytes',n,'insns',len(r),'nops',len(nn),[hex(x[0]-a) for x in nn][:40],'jumps at a 32 border',len(cross),cross[:12])
    if f=='HERE_turns':
        a,n,r=fn(D,f); import collections
        i0=[i for i,x in enumerate(r) if 'vpmaddubsw' in x[2]][0]-1
        i1=[i for i,x in enumerate(r) if re.match(r'jb ',x[2]) and int(x[2].split()[1],16)==r[i0][0]]
        print('turn from',hex(r[i0][0]-a),'to',hex(r[i1[0]][0]+r[i1[0]][1]-a),'insns',i1[0]-i0+1,'windows',(r[i1[0]][0]+r[i1[0]][1]-r[i0][0]+31)//32)
