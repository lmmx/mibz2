# Instruction lists for the pricing model only; nothing here is ever run.
o=['.intel_syntax noprefix','.text']
def L(n,al=False):
    if al: o.append('.p2align 5')
    o.append('z_'+n+':')
def I(s):
    for y in s.replace(';','\n').split('\n'):
        y=y.strip()
        if not y: continue
        if y[0]=='j': a,b=y.split(); y=a+' z_'+b
        o.append('    '+y)
# ---------------------------------------------------------------- the log front
# transpose 32 x 32 bytes: 32 loads (16 with the other half folded), 160 shuffles, 32 stores
L('TR',True)
for k in range(16): I(f'vmovdqu ymm{k%8},[rsi+{32*k}]')
for s in range(5):
    for k in range(32):
        a=(k*3+s)%15
        if s==0 and k%2: I(f'vpunpcklbw ymm{a},ymm{(a+5)%15},[rsi+{32*(k//2+16)}]')
        elif s==4: I(f'vperm2i128 ymm{a},ymm{(a+5)%15},ymm{(a+9)%15},0x20')
        else: I(f'vpunpckhbw ymm{a},ymm{(a+5)%15},ymm{(a+9)%15}')
for k in range(32): I(f'vmovdqu [rdi+{32*k}],ymm{k%15}')
L('TRE'); I('add rsi,512; cmp rsi,rcx; jb TR')
# compare rows from rank rows: 2 vectors a turn
L('HL',True)
for k in range(4): I(f'vpminub ymm0,ymm14,[rsi+{32*k}]; vpsubb ymm0,ymm13,ymm0; vmovdqu [rdi+{32*k}],ymm0')
I('add rsi,128; add rdi,128; cmp rsi,rcx; jb HL')
# trace: 8 targets against the rows before them
def trace(p, final):
    L(p+'0',True)
    for k in range(8): I(f'vmovdqu ymm{k},[rsi+{32*k}]; vpsubb ymm{k},ymm{k},ymm9')
    for i in range(6,-1,-1):
        for k in range(i+1,8): I(f'vpcmpgtb ymm8,ymm{k},[rsi+{32*i}]; vpsubb ymm{k},ymm{k},ymm8')
    I(f'lea rax,[rsi-128]; cmp rax,rcx; jb {p}2')
    L(p+'1',True)
    for i in range(3,-1,-1):
        for k in range(8): I(f'vpcmpgtb ymm8,ymm{k},[rax+{32*i}]; vpsubb ymm{k},ymm{k},ymm8')
    I(f'sub rax,128; cmp rax,rcx; jae {p}1')
    L(p+'2')
    if final=='low':
        for k in range(8): I(f'vpsubb ymm{k},ymm15,ymm{k}; vmovdqu [rdi+{32*k}],ymm{k}')
    else: # joins the two: rank row over 191 takes the high trace
        for k in range(8): I(f'vpsubb ymm{k},ymm15,ymm{k}; vpcmpgtb ymm8,ymm14,[r8+{32*k}]; vpblendvb ymm{k},ymm{k},[rdi+{2048+32*k}],ymm8; vmovdqu [rdi+{32*k}],ymm{k}')
        I('add r8,256')
    I(f'add rdi,256; add rsi,256; cmp rdi,rdx; jb {p}0')
trace('TL','low'); trace('TH','high')
# 9-bit places for alphabets over 192
L('WD',True)
I('''vmovdqu ymm0,[rsi]; vpcmpgtb ymm1,ymm14,[rsi+r9]; vpermq ymm0,ymm0,0xd8; vpermq ymm1,ymm1,0xd8
vpminub ymm3,ymm0,ymm13; vpcmpeqb ymm3,ymm3,ymm0; vpand ymm1,ymm1,ymm3
vpunpcklbw ymm2,ymm0,ymm1; vpunpckhbw ymm0,ymm0,ymm1; vmovdqu [rdi],ymm2; vmovdqu [rdi+32],ymm0
add rsi,32; add rdi,64; cmp rsi,rcx; jb WD''')
# widths of one window: 8 a turn
L('WX',True)
for k in range(8):
    I(f'vpmovzxbd ymm0,[rsi+{8*k}]; vpslld ymm1,ymm0,8; vpslld ymm0,ymm0,2; vmovdqu [rsp+{0x400+32*k}],ymm1; vmovdqu [rsp+{0x600+32*k}],ymm0')
L('WXE'); I('add rsi,64')
# a strip's width into both arrays
L('SP'); I('mov eax,[r12]; mov ecx,[r12+4]; add r12,8; mov edx,eax; shl edx,8; shl eax,2; mov [rsp+rcx*4+0x400],edx; mov [rsp+rcx*4+0x600],eax; cmp r12,r13; jb SP')
# the main loop: 8 runs a turn. r10 places, rbx the list's base, r11 the log's end, rdi the table, rsi window's widths
for W in 'NW':
    L('M'+W,True)
    I('mov [r14],rdi; add r14,8')
    for k in range(8):
        ld=f'movzx eax,byte ptr [r10+{k}]' if W=='N' else f'movzx eax,word ptr [r10+{2*k}]'
        I(f'''{ld}
        vpbroadcastd ymm0,[rbx+rax*4]
        mov dword ptr [rbx+rax*4],r15d
        vpaddd ymm1,ymm0,ymm15
        vpaddd xmm0,xmm0,[rsi+{4*k}]
        vmovdqu [rdi],ymm1
        mov edx,[rsi+{512+4*k}]
        vmovd [r11-{4*k+4}],xmm0
        add rdi,rdx''')
    I(f'add r10,{8 if W=="N" else 16}; sub r11,32; add rsi,32; cmp r11,r9; ja M{W}')
# squeeze: 8 entries a group, from the far end down, kept entries against the high end
L('Q',True)
for k in range(4):
    I(f'''vmovdqu ymm0,[rsi-{32*k+32}]
    vpcmpeqd ymm1,ymm0,ymm14
    vmovmskps eax,ymm1
    vpmovzxbd ymm1,[r8+rax*8]
    vpermd ymm0,ymm1,ymm0
    vmovdqu [rdi+rcx*4-{32*k+32}],ymm0
    popcnt eax,eax
    add rcx,rax''')
I('sub rsi,128; sub rdi,128; cmp rsi,r9; ja Q')
# long runs of a window
L('G0'); I('vmovdqu ymm0,[rsi]; vpcmpgtb ymm0,ymm0,ymm13; vpmovmskb eax,ymm0; vmovdqu ymm0,[rsi+32]; vpcmpgtb ymm0,ymm0,ymm13; vpmovmskb ecx,ymm0; shl rcx,32; or rax,rcx; je G9')
L('G1',True); I('''tzcnt rcx,rax; blsr rax,rax; mov edx,ecx; shr edx,3
mov rdi,[rsp+rdx*8+0x900]; mov rbp,[rsi+rdx*8]; lea r8d,[rcx*8]; and r8d,56; bzhi rbp,rbp,r8; vmovq xmm0,rbp; vpsadbw xmm0,xmm0,xmm12; vmovd ebp,xmm0
lea rdi,[rdi+rbp*4]; mov edx,[rsp+rcx*4+0x600]; vpbroadcastd ymm0,[rdi]; vpaddd ymm1,ymm0,ymm11; vmovdqu [rdi+32],ymm1
lea ebp,[rdx*8-1024]; shl ebp,3; vmovd xmm2,ebp; vpbroadcastd ymm2,xmm2; vpaddd ymm2,ymm2,ymm0; vpaddd ymm2,ymm2,ymm15; vmovdqu [rdi+rdx-32],ymm2
cmp edx,96; ja G3''')
L('G2'); I('test rax,rax; jne G1')
L('G3'); I('add rdi,64; sub edx,64')
L('G4',True); I('vpaddd ymm1,ymm1,ymm10; vmovdqu [rdi],ymm1; add rdi,32; sub edx,32; cmp edx,32; ja G4')
L('G5'); I('jmp G2')
L('G9'); I('mov rax,[rsp+0x20]; add rax,64; mov [rsp+0x20],rax; cmp rax,[rsp+0x28]; mov rsi,[rsp+0x30]; jb G0')
# structure: digits, two-digit sums, widths up to 16; literals packed 8 symbols at a time by a table of shuffles
L('S1',True)
for k in range(2): I(f'''vmovdqu ymm0,[rsi+{32*k}]; vpminub ymm1,ymm0,ymm15; vpcmpeqb ymm1,ymm1,ymm0; vpsubb ymm2,ymm0,ymm14; vpand ymm2,ymm2,ymm1; vmovdqu [rdi+{32*k}],ymm2
 vpmovmskb eax,ymm1; vpcmpeqb ymm3,ymm0,ymm13; vpmovmskb edx,ymm3; mov [r8+{4*k}],eax; mov [r9+{4*k}],edx''')
I('add rsi,64; add rdi,64; add r8,8; add r9,8; cmp rsi,rcx; jb S1')
L('S2',True)
for k in range(2): I(f'''vmovdqu ymm0,[rsi+{32*k}]; vmovdqu ymm1,[rsi+{32*k+1}]; vpaddb ymm1,ymm1,ymm1; vpaddb ymm1,ymm1,ymm0; vpcmpeqb ymm2,ymm0,ymm13; vpandn ymm1,ymm2,ymm1; vmovdqu [rdi+{32*k}],ymm1''')
I('add rsi,64; add rdi,64; cmp rsi,rcx; jb S2')
L('S3',True)
I('''vmovdqu ymm0,[r8+1]; vmovdqu ymm1,[r8+3]; vpcmpgtb ymm2,ymm0,ymm12; vpand ymm1,ymm1,ymm2; vpaddb ymm1,ymm1,ymm1; vpaddb ymm1,ymm1,ymm1; vpaddb ymm0,ymm0,ymm1
 vpcmpgtb ymm2,ymm0,ymm11; vpand ymm2,ymm2,[r9+5]; vpaddb ymm0,ymm0,ymm2; vpsubb ymm0,ymm0,ymm14; vpcmpgtb ymm2,ymm0,ymm10; vpor ymm0,ymm0,ymm2; vmovdqu [rsp+0x40],ymm0
 vpmovmskb r10d,ymm2; mov eax,[r12]; andn r10d,eax,r10d; mov [r14],rdi''')
for k in range(4): I(f'''movzx eax,byte ptr [r12+{k}]; vmovq xmm1,[rsi+{8*k}]; vmovhps xmm1,xmm1,[rsp+{0x40+8*k}]; popcnt edx,eax; shl eax,4; vpshufb xmm1,xmm1,[r13+rax]; vmovq [rdi],xmm1; vmovhps [rdi+rbx],xmm1; sub rdi,rdx''')
for k in range(2): I(f'tzcnt eax,r10d; blsr r10d,r10d; add eax,esi; mov [r15+{4*k}],eax')
I('popcnt eax,r10d; lea r15,[r15+rax*4]; add rsi,32; add r8,32; add r9,32; add r12,4; add r14,8; cmp rsi,rcx; jb S3')
# a strip's exact width and place among the packed literals
L('S4',True)
I('''mov eax,[r15]; add r15,4; mov edx,eax; shr edx,3; mov rcx,[r8+rdx+0x10]; mov rdi,[r9+rdx+0x10]; shrx rcx,rcx,rax; shrx rdi,rdi,rax; not rcx; tzcnt rcx,rcx; cmp ecx,21; ja S5
 bzhi rdi,rdi,rcx; bts rdi,rcx; mov edx,eax; shr edx,5; mov ebx,[r12+rdx*4]; bzhi ebx,ebx,eax; popcnt ebx,ebx; mov edx,[r14+rdx*8]; add edx,ebx; mov [r10],edi; mov [r10+4],edx; add r10,8; cmp r15,r11; jb S4''')
L('S5'); I('nop')
# long runs, listed over a batch: up to 8 a window over 8 rows, up to 4 over 24
L('P0',True); I('''vmovdqu ymm0,[rsi]; vmovdqu ymm1,[rsi+32]; vpcmpgtb ymm2,ymm0,ymm13; vpcmpgtb ymm3,ymm1,ymm13; vpmovmskb eax,ymm2; vpmovmskb ecx,ymm3; shl rcx,32; or rax,rcx
 vpcmpgtb ymm2,ymm0,ymm12; vpcmpgtb ymm3,ymm1,ymm12; vpmovmskb edx,ymm2; vpmovmskb ecx,ymm3; shl rcx,32; or rdx,rcx; popcnt rbx,rax; popcnt rbp,rdx''')
for k in range(8): I(f'tzcnt rcx,rax; blsr rax,rax; add ecx,esi; mov [rdi+{4*k}],ecx')
for k in range(4): I(f'tzcnt rcx,rdx; blsr rdx,rdx; add ecx,esi; mov [r8+{4*k}],ecx')
I('lea rdi,[rdi+rbx*4]; lea r8,[r8+rbp*4]; add rsi,64; cmp ebx,8; ja P9'); L('P0E'); I('cmp rsi,r9; jb P0'); L('P9'); I('nop')
L('P1',True); I('''mov ecx,[rsi]; add rsi,4; mov edx,ecx; shr edx,3; mov rdi,[r10+rdx*8]; mov rbp,[r11+rdx*8]; lea r8d,[rcx*8]; and r8d,56; bzhi rbp,rbp,r8; vmovq xmm0,rbp; vpsadbw xmm0,xmm0,xmm12; vmovd ebp,xmm0
lea rdi,[rdi+rbp*4]; mov edx,[r12+rcx*4]; vpbroadcastd ymm0,[rdi]; vpaddd ymm1,ymm0,ymm11; vmovdqu [rdi+32],ymm1; vmovd xmm2,edx; vpbroadcastd ymm2,xmm2; vpslld ymm2,ymm2,6; vpaddd ymm2,ymm2,ymm0; vpaddd ymm2,ymm2,ymm9; vmovdqu [rdi+rdx-32],ymm2
cmp rsi,r9; jb P1''')
L('P3',True); I('''mov ecx,[rsi]; add rsi,4; mov edx,ecx; shr edx,3; mov rdi,[r10+rdx*8]; mov rbp,[r11+rdx*8]; lea r8d,[rcx*8]; and r8d,56; bzhi rbp,rbp,r8; vmovq xmm0,rbp; vpsadbw xmm0,xmm0,xmm12; vmovd ebp,xmm0
lea rdi,[rdi+rbp*4+64]; mov edx,[r12+rcx*4]; vpbroadcastd ymm1,[rdi-64]; vpaddd ymm1,ymm1,ymm9; sub edx,64''')
L('P4',True); I('vpaddd ymm1,ymm1,ymm10; vmovdqu [rdi],ymm1; add rdi,32; sub edx,32; cmp edx,32; ja P4')
L('P5'); I('cmp rsi,r9; jb P3')
# ---------------------------------------------------------------- the walk: 32 lanes, rows on the stack, rdi the tile
def hop(k, base, r='eax', s='ebx', big='rax', sbig='rbx', sb='al'):
    I(f'mov {r},[rsp+{0x100+4*k}]; mov {r},[rsi+{big}*4]; test {r},{r}; js WMARK; mov [rdi+{256*k}],{sb}')
    if base: I(f'movzx {s},{sb}; shr {r},8; add {r},[rsp+{sbig}*4+0x200]')
    else: I(f'shr {r},8')
    I(f'mov [rsp+{0x100+4*k}],{r}; prefetcht0 [rsi+{big}*4]')
for name,base in (('A',0),('B',1)):
    L('W'+name,True)
    for k in range(32):
        L(f'W{name}{k}'); hop(k,base)
    L(f'W{name}E'); I(f'add rdi,1; test edi,255; jne W{name}')
L('WMARK'); I('nop')
# walk with a half-size table: 9-bit page and 7-bit place in it, one directory a 32,768 rows
L('WC',True)
for k in range(32):
    L(f'WC{k}'); I(f'''mov eax,[rsp+{0x100+4*k}]; movzx ebx,word ptr [rsi+rax*2]; shr eax,6; and eax,0xfffffe00; mov ecx,ebx; shr ebx,7; and ecx,127; add ebx,eax
    mov eax,[r13+rbx*4]; test eax,eax; js WMARK; mov [rdi+{256*k}],al; shr eax,8; add eax,ecx; mov [rsp+{0x100+4*k}],eax; prefetcht0 [rsi+rax*2]''')
L('WCE'); I('add rdi,1; test edi,255; jne WC')
# walk over runs: a bit a row for run starts with counts beside the words, an entry a run
L('WR',True)
for k in range(32):
    L(f'WR{k}'); I(f'''mov eax,[rsp+{0x100+4*k}]; mov ebx,eax; shr ebx,6; shl ebx,4; not eax; mov rcx,[r13+rbx]; shlx rcx,rcx,rax; popcnt rcx,rcx; add ecx,[r13+rbx+8]; not eax
    mov ebx,[rsi+rcx*4]; mov [rdi+{256*k}],bl; shr ebx,8; add eax,ebx; and eax,0xfffff; mov [rsp+{0x100+4*k}],eax; shr eax,6; shl eax,4; prefetcht0 [r13+rax]''')
L('WRE'); I('add rdi,1; test edi,255; jne WR')
# the walk with the next block's lane: P = hops before each lookup. Huffman: r8 buf r9 acc r10 table r11 stop r12 in; rdx 54 rcx 6
def refill():
    I('mov rbp,[r12]; bswap rbp; andn rbx,r9,r11; shrx rbp,rbp,rbx; or r8,rbp; rorx ebx,r9d,3; and ebx,7; add r12,rbx; and r9,-57')
def look(p,test):
    L(p+'a'); I(f'shrx rax,r8,rdx; mov eax,[r10+rax*4]')
    if test: refill()
    I(f'movzx ebp,al; shlx r8,r8,rax; shrx rbx,r9,rcx; shr eax,8; mov [rbx],eax; add r9,rbp')
    L(p+'b'); I(f'cmp r9,r11; ja {p}e')
    if test: L(p+'t'); I(f'test ebp,ebp; je {p}s')
    L(p+'r')
def look_out(p,test):
    L(p+'e'); I('''shrx rax,r9,rcx; lea rbx,[r11+1]; shrx rbx,rbx,rcx; sub rax,rbx; mov rcx,[rsp+8]; movzx edx,byte ptr [rbx+1]; movzx ebx,byte ptr [rbx]
    movzx edx,byte ptr [rcx+rdx]; movzx ebx,byte ptr [rcx+rbx]; add edx,ebx; shl ebx,8; shl edx,16; or ebx,edx; shl eax,3; shrx ebx,ebx,eax; movzx ebx,bl
    mov eax,r9d; and eax,63; sub rax,rbx; lea rax,[rax+r12*8-63]; mov r12,rax; shr r12,3; mov r8,[r12]; bswap r8; and eax,7; shlx r8,r8,rax; add r12,7; lea r9,[r11+rax+8]
    mov rbp,[rsp+0x10]; movzx ebx,word ptr [rbp]; movzx eax,word ptr [rbp+2]; add rbp,4; mov [rsp+0x10],rbp; shl ebx,8; mov r10,[rsp+0x18]; add r10,rbx; lea rcx,[r10+0x6000]; mov [rsp+8],rcx
    shl eax,6; add r11,rax; mov ecx,6; mov edx,54''')
    I(f'jmp {p}r')
    if test:
        L(p+'s'); I('''shrx rax,r8,rdx; mov eax,[r10+rax*4]; mov ebx,eax; shr ebx,24; shrx rbp,r8,rbx; and ebp,1023; shr eax,8; movzx eax,ax; add eax,ebp; movzx eax,word ptr [r10+rax*2+0x7000]; cmp eax,0xffff''')
        I(f'je {p}r'); L(p+'s2'); I('movzx ebp,al; shlx r8,r8,rax; shrx rbx,r9,rcx; shr eax,8; mov [rbx],al; add r9,rbp'); refill(); I(f'cmp r9,r11; ja {p}r'); L(p+'s3'); I(f'jmp {p}r')
for P in (2,4,8):
    L(f'X{P}',True); n=0
    for k in range(32):
        L(f'X{P}h{k}'); hop(k,1)
        if k%P==P-1: look(f'X{P}l{n}', n%4==3); n+=1
    L(f'X{P}E'); I(f'add rdi,1; test edi,255; jne X{P}')
    for m in range(n): look_out(f'X{P}l{m}', m%4==3)
# the lane alone
L('Y',True)
for m in range(4): look(f'Yl{m}', m==3)
L('YE'); I('jmp Y')
for m in range(4): look_out(f'Yl{m}', m==3)
# two lanes over two blocks
import re
def swap(f,*a):
    global o
    n=len(o); f(*a)
    mp={'r8':'r13','r9':'r14','r9d':'r14d','r10':'r15','r11':'rsi','r12':'rdi'}
    for i in range(n,len(o)):
        if not o[i].endswith(':') and ' z_' not in o[i]: o[i]=re.sub(r'\b(r8|r9d|r9|r10|r11|r12)\b',lambda m:mp[m.group(1)],o[i]).replace('[rsp+8]','[rsp+0x48]').replace('[rsp+0x10]','[rsp+0x50]').replace('[rsp+0x18]','[rsp+0x58]')
L('Z',True)
for m in range(4): look(f'ZA{m}',m==3); swap(look,f'ZB{m}',m==3)
L('ZE'); I('jmp Z')
for m in range(4): look_out(f'ZA{m}',m==3); swap(look_out,f'ZB{m}',m==3)
# ---------------------------------------------------------------- the front with the last block's walk woven in: a hop after every EV instructions
# rows [rsp+rbp*4+..], bytes [rsp+rbp+..], links r13, bases [rsp+r12*4+..]; ecx r12d are the hop's own
def hopw(i): return [f'mov ecx,[rsp+rbp*4+{0x3000+4*i-128}]','mov ecx,[r13+rcx*4]','test ecx,ecx','js WMARK',f'mov [rsp+rbp+{0x8000+i}],cl','movzx r12d,cl','shr ecx,8','add ecx,[rsp+r12*4+0x2000]',f'mov [rsp+rbp*4+{0x3000+4*i}],ecx','prefetcht0 [r13+rcx*4]']
def weave(names, ev, tag):
    global o
    src=o[:]; out=[]; on=False; body=[]; 
    lab=[x for x in src if x.endswith(':')]
    i=0
    while i<len(src):
        x=src[i]
        if x.endswith(':') and x[2:-1] in names:
            n=x[2:-1]; j=i+1; b=[]
            while not src[j].endswith(':'):
                if not src[j].startswith('.p2'): b.append(src[j].strip())
                j+=1
            o.append('.p2align 5'); o.append(f'z_{tag}{n}:')
            # keep the last compare and branch, and what sets flags for it, at the end
            c=0; h=0; res=[]
            tail=2 if b[-1][0]=='j' else 0
            m=b[:len(b)-tail] if tail else b
            for y in m:
                res.append(y); c+=1
                if c%ev==0: res+=hopw(h); h+=1
            if h==0: res+=hopw(0); h=1
            res.append(f'add rbp,{h}')
            res+=b[len(b)-tail:] if tail else []
            for y in res:
                if y[0]=='j' and ' z_' not in y: a_,b_=y.split(); y=a_+' z_'+b_
                o.append('    '+y)
            i=j
        else: i+=1
FR=['S1','S2','TR','TRE','HL','TL0','TL1','TL2','TH0','TH1','TH2','WD','WX','MN','MW','Q']
for ev in (3,4,5,7,10,14): weave(FR,ev,f'v{ev}')
for ev in (4,5,6,8): weave(['TR','TRE','HL','TL0','TL1','TL2','TH0','TH1','TH2','WD','S1','S2'],ev,f'u{ev}')
L('END'); I('nop')
open('k.s','w').write('\n'.join(o)+'\n')
