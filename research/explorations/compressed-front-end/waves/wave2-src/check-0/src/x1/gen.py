# Instruction lists for the core model only; nothing here is ever run.
import json
o=['.intel_syntax noprefix','.text']
def L(n,al=False):
    if al: o.append('.p2align 5')
    o.append(n+':')
def I(s): o.extend('    '+y.strip() for y in s.replace(';','\n').split('\n') if y.strip())
F={}; at=0x1000
def fr(n,sz,al=64):
    global at
    at=(at+al-1)//al*al; F[n]=at; at+=sz
for n,s in (('X',320+32),('M',320+32),('X2',320+32),('M2',320+32),('CNT',1024),('R',3136),('W8',3136),('TR',2048),('V',2048),('OFF',256),('SPL',256),('Z',2048),('CODE',4096+32),('W32',256),('Q',1024+64),('WR',1024+64),('MK',128+8),('EX',256),('E0',1408),('K0',352),('E1',1408),('K1',352),('WS',256),('WQ',256),('OL',64),('R2_',3136),('W82',3136)): fr(n,s)
F['END']=at
json.dump(F,open('frame.json','w'))
L('X_NOP'); I('nop')
L('BBX'); I('mov rax,[rsp+0x60]; mov [rsp+0x60],rax')
# ---- structure, 32 symbols a turn
L('S1',True); I('''vpminub ymm0,ymm15,[rsi]; vpminub ymm1,ymm15,[rsi+1]; vpsllw ymm1,ymm1,2; vpaddb ymm1,ymm1,ymm0; vmovdqa [rdi],ymm1; vpcmpeqb ymm0,ymm0,ymm15; vpmovmskb eax,ymm0; mov [r10],eax
  add rsi,32; add rdi,32; add r10,4; cmp rdi,rdx; jb S1''')
D=F['WR']-F['Q']; E=F['W8']-F['R']
L('S2',True); I(f'''vmovdqu ymm0,[rdi+1]; vmovdqu ymm1,[rdi+3]; vmovdqu ymm2,[rdi+5]; vpshufb ymm3,ymm10,ymm0; vpshufb ymm4,ymm11,ymm0; vpshufb ymm5,ymm12,ymm1; vpshufb ymm6,ymm11,ymm1; vpshufb ymm7,ymm13,ymm2
  vpand ymm7,ymm7,ymm6; vpaddb ymm5,ymm5,ymm7; vpand ymm5,ymm5,ymm4; vpaddb ymm3,ymm3,ymm5; vmovdqa [rdi+{D}],ymm3; vpcmpgtb ymm4,ymm3,ymm14; vpmovmskb eax,ymm4; test eax,eax; jne S2X''')
L('S2B')
for g in range(4): I(f'''movzx ecx,byte ptr [r10+{g}]; vmovq xmm0,qword ptr [rsi+{8*g}]; vmovq xmm1,qword ptr [rdi+{D+8*g}]; vmovq xmm2,qword ptr [r8+rcx*8]; vpshufb xmm0,xmm0,xmm2; vpshufb xmm1,xmm1,xmm2; vmovq qword ptr [r9],xmm0; vmovq qword ptr [r9+{E}],xmm1; add r9,[r11+rcx*8]''')
I('add rsi,32; add rdi,32; add r10,4; cmp rdi,rdx; jb S2')
L('S2X') # one long run: find it, its width from two bit masks, note it
I('''tzcnt ecx,eax; add rcx,rdi; mov rax,[rsp+0x20]; vmovdqu ymm0,[rsi]; vpcmpeqb ymm1,ymm0,ymm9; vpmovmskb eax,ymm1; vpcmpeqb ymm2,ymm0,ymm15; vpmovmskb ebx,ymm2; or ebx,eax; not ebx; tzcnt ebx,ebx; bzhi eax,eax,ebx; add eax,ebx
  mov ebx,[r10]; mov r12d,ebx; popcnt r12d,r12d; add r12,r9; mov r13,[rsp+0x28]; mov [r13],r12; mov [r13+8],eax; add r13,12; mov [rsp+0x28],r13; cmp ebx,22; ja X_NOP''')
L('S2Y'); I('jmp S2B')
L('S3',True); I(f'''vmovdqu ymm0,[rdi+1]; vmovdqu ymm1,[rdi+3]; vmovdqu ymm2,[rdi+5]; vpshufb ymm3,ymm10,ymm0; vpshufb ymm4,ymm11,ymm0; vpshufb ymm5,ymm12,ymm1; vpshufb ymm6,ymm11,ymm1; vpshufb ymm7,ymm13,ymm2
  vpand ymm7,ymm7,ymm6; vpaddb ymm5,ymm5,ymm7; vpand ymm5,ymm5,ymm4; vpaddb ymm3,ymm3,ymm5; vmovdqa [rdi+{D}],ymm3; vpcmpgtb ymm4,ymm3,ymm14; vpmovmskb eax,ymm4; test eax,eax; jne S3X''')
L('S3B')
for g in range(2): I(f'''movzx ecx,byte ptr [r10+{2*g}]; movzx eax,byte ptr [r10+{2*g+1}]; vmovq xmm2,qword ptr [r8+rcx*8]; vmovhps xmm2,xmm2,qword ptr [r12+rax*8]; vmovdqu xmm0,[rsi+{16*g}]; vmovdqa xmm1,[rdi+{D+16*g}]; vpshufb xmm0,xmm0,xmm2; vpshufb xmm1,xmm1,xmm2
  vmovq qword ptr [r9],xmm0; vmovq qword ptr [r9+{E}],xmm1; add r9,[r11+rcx*8]; vmovhps qword ptr [r9],xmm0; vmovhps qword ptr [r9+{E}],xmm1; add r9,[r11+rax*8]''')
I('add rsi,32; add rdi,32; add r10,4; cmp rdi,rdx; jb S3')
L('S3X') # one long run: find it, its width from two bit masks, note it
I('''tzcnt ecx,eax; add rcx,rdi; mov rax,[rsp+0x20]; vmovdqu ymm0,[rsi]; vpcmpeqb ymm1,ymm0,ymm9; vpmovmskb eax,ymm1; vpcmpeqb ymm2,ymm0,ymm15; vpmovmskb ebx,ymm2; or ebx,eax; not ebx; tzcnt ebx,ebx; bzhi eax,eax,ebx; add eax,ebx
  mov ebx,[r10]; mov r12d,ebx; popcnt r12d,r12d; add r12,r9; mov r13,[rsp+0x28]; mov [r13],r12; mov [r13+8],eax; add r13,12; mov [rsp+0x28],r13; cmp ebx,22; ja X_NOP''')
L('S3Y'); I('jmp S3B')
L('SC',True) # a chunk's own work
I('\n'.join(['mov rax,[rsp+0x100]; lea rcx,[rax+64]; add rdx,rcx; cmp rdx,[rsp+0x108]; mov [rsp+0x108],rdx']*4))
L('MV',True); I('vmovdqu ymm0,[rsi]; vmovdqu ymm1,[rsi+3136]; vmovdqu [rdi],ymm0; vmovdqu [rdi+3136],ymm1; add rsi,32; add rdi,32; cmp rsi,rdx; jb MV')
L('P255',True); I('mov eax,[r8]; add r8,4; sub eax,[rsp+0x40]; mov ecx,eax; shr ecx,5; mov edx,[rsp+rcx*4+0x4000]; bzhi edx,edx,eax; popcnt edx,edx; movzx ecx,word ptr [rsp+rcx*2+0x4000]; add edx,ecx; mov byte ptr [rsp+rdx+0x1800],0; cmp r8,r9; jb P255')
# ---- transpositions: 16 columns of 32 windows
def tin():
    for h in (1,0):
        r=[f'ymm{i}' for i in range(8)]; free=[f'ymm{i}' for i in range(8,16)]
        for k in range(8): I(f'vmovdqu xmm{k},[rsi+{64*(k)}]; vinserti128 ymm{k},ymm{k},[rsi+{64*(k)}],1')
        for st in range(3):
            n=[None]*8
            for k in range(4):
                a,b=r[k],r[k+4]; t=free.pop(0)
                I(f'vpunpcklbw {t},{a},{b}; vpunpckhbw {a},{a},{b}'); n[2*k]=t; n[2*k+1]=a; free.append(b)
            r=n
        if h==1:
            for k in range(8): I(f'vmovdqa [rsp+{F["SPL"]+32*k}],{r[k]}')
        else:
            for k in range(8):
                t=free[0]
                I(f'vpunpcklbw {t},{r[k]},[rsp+{F["SPL"]+32*k}]; vpunpckhbw {r[k]},{r[k]},[rsp+{F["SPL"]+32*k}]')
                I(f'vpaddb {t},{t},[rsp+0x80]; vpaddb {r[k]},{r[k]},[rsp+0x80]; vmovdqa [rdi+{64*k}],{t}; vmovdqa [rdi+{64*k+32}],{r[k]}')
L('TI',True); tin(); I('add rsi,16; add rdi,512; cmp rdi,rdx; jb TI')
def tout():
    for h in (1,0):
        r=[f'ymm{i}' for i in range(8)]; free=[f'ymm{i}' for i in range(8,15)]
        for k in range(8): I(f'vpsubb ymm{k},ymm15,[rsi+{32*(k+8*h)}]')
        for st in range(3):
            n=[None]*8
            for k in range(4):
                a,b=r[k],r[k+4]; t=free.pop(0)
                I(f'vpunpcklbw {t},{a},{b}; vpunpckhbw {a},{a},{b}'); n[2*k]=t; n[2*k+1]=a; free.append(b)
            r=n
        if h==1:
            for k in range(8): I(f'vmovdqa [rsp+{F["SPL"]+32*k}],{r[k]}')
        else:
            for k in range(8):
                t=free[0]
                I(f'vpunpcklbw {t},{r[k]},[rsp+{F["SPL"]+32*k}]; vpunpckhbw {r[k]},{r[k]},[rsp+{F["SPL"]+32*k}]')
                I(f'vmovdqu [rdi+{128*k}],{"x"+t[1:]}; vextracti128 [r8+{128*k}],{t},1; vmovdqu [rdi+{128*k+64}],{"x"+r[k][1:]}; vextracti128 [r8+{128*k+64}],{r[k]},1')
L('TO',True); tout(); I('add rdi,16; add r8,16; add rsi,512; cmp rsi,rdx; jb TO')
# ---- the trace: tiles of 8 rows (literals i0..i0+7 of 32 windows), moves from the nearest back to the window's first
L('T1L',True)
for k in range(8): I(f'vpaddb ymm{k},ymm12,[rsi+{32*k}]')
L('T2L',True)
for k in range(8): I(f'vpcmpgtb ymm14,ymm12,[rsi+{32*k}]; vpand ymm14,ymm14,ymm13; vmovdqa [rsp+{F["OFF"]+32*k}],ymm14; vpaddb ymm{k},ymm14,[rsi+{32*k}]; vpaddb ymm{k},ymm{k},ymm11')
for k in range(6): I(f'vmovdqa ymm{8+k},[rsp+{F["OFF"]+32*k}]')
def step(cl,u,lo,p='rsi'):
    I(f'vmovdqa ymm15,[{p}+{32*u}]')
    for k in range(lo,8):
        if cl==1: I(f'vpcmpgtb ymm14,ymm15,ymm{k}; vpaddb ymm{k},ymm{k},ymm14')
        else: I(f'vpaddsb ymm14,ymm15,'+(f'ymm{8+k}' if k<6 else f'[rsp+{F["OFF"]+32*k}]')+f'; vpcmpgtb ymm14,ymm14,ymm{k}; vpaddb ymm{k},ymm{k},ymm14')
for cl in (1,2):
    L(f'T{cl}T')
    for u in range(6,-1,-1): step(cl,u,u+1)
    I(f'test rcx,rcx; je T{cl}S')
    L(f'T{cl}R',True)
    for u in range(7,-1,-1): step(cl,u,0,'rdx')
    I(f'sub rdx,256; cmp rdx,rbx; jae T{cl}R')
    L(f'T{cl}S')
    for k in range(8): I(f'vmovdqa [rdi+{32*k}],ymm{k}')
    I(f'add rsi,256; add rdi,256; lea rdx,[rsi-256]; add rcx,1; cmp rdi,r8; jb T{cl}L')
L('WD',True) # two classes: one byte and the rank's class to a 16-bit place
for k in range(4): I(f'vpaddb xmm2,xmm15,[rsi+{16*k}]; vpmovzxbw ymm2,xmm2; vpmovzxbw ymm1,[rdi+{16*k}]; vpcmpgtw ymm2,ymm14,ymm2; vpand ymm2,ymm2,ymm14; vpaddw ymm1,ymm1,ymm2; vmovdqa [rdx+{32*k}],ymm1')
I('add rsi,64; add rdi,64; add rdx,128; cmp rdx,rcx; jb WD')
L('W4',True)
for k in range(8): I(f'vpmovzxbd ymm0,[rdi+{8*k}]; vmovdqa [rsp+{F["W32"]+32*k}],ymm0')
# ---- a window: 16 literals a turn
for cl in (1,2):
  for cv in ('a','b'):
    L(f'C{cl}{cv}',True)
    for i in range(16):
        I(f'movzx eax,'+(f'byte ptr [rsi+{i}]' if cl==1 else f'word ptr [rsi+{2*i}]')+f'; movzx ecx,byte ptr [rsp+rax+{F["X"]}]; mov byte ptr [rsp+rax+{F["M"]}],r15b; mov byte ptr [r8+{i}],cl')
        if cv=='a': I(f'movzx edx,byte ptr [rdi+{i}]; add [rsp+rcx*4+{F["CNT"]}],edx')
        else: I(f'mov edx,[rsp+rcx*4+{F["CNT"]}]; add edx,[rdi+{4*i}]; mov [rsp+rcx*4+{F["CNT"]}],edx')
    I(f'add rsi,{16*cl}; add rdi,{16 if cv=="a" else 64}; add r8,16; cmp r8,r9; jb C{cl}{cv}')
L('REC',True)
for h in range(2): I(f'vmovdqu ymm0,[r8+{32*h}]; vmovdqu ymm1,[rdi+{32*h}]; vpunpcklbw ymm2,ymm1,ymm0; vpunpckhbw ymm3,ymm1,ymm0; vperm2i128 ymm4,ymm2,ymm3,32; vperm2i128 ymm5,ymm2,ymm3,49; vmovdqu [r14+{64*h}],ymm4; vmovdqu [r14+{64*h+32}],ymm5')
I('add r14,128; mov rax,[rsp+0x30]; cmp r12,[rax]; jae RECX')
L('REC2'); I('mov rsi,[rsp+0x48]')
L('RECX'); I('''mov rcx,[rax]; add rax,12; mov [rsp+0x30],rax; sub rcx,r12; movzx edx,byte ptr [r8+rcx]; mov r10d,[rax-4]; lea r10d,[r10-127]; add [rsp+rdx*4+0x1480],r10d; shl edx,8; or edx,127; vmovd xmm0,edx; vpbroadcastw ymm0,xmm0; lea r11,[r14+2*rcx-126]; mov rax,r10; imul rax,rax,0x204082; shr rax,28; sub [rsp+0x50],rax; jb X_NOP''')
L('RECP'); I('vmovdqu [r11],ymm0; add r11,32; sub r10d,2032; ja RECP')
L('RECQ')
for h in range(2): I(f'vmovdqu ymm0,[r8+{32*h}]; vmovdqu ymm1,[rdi+{32*h}]; vpunpcklbw ymm2,ymm1,ymm0; vpunpckhbw ymm3,ymm1,ymm0; vperm2i128 ymm4,ymm2,ymm3,32; vperm2i128 ymm5,ymm2,ymm3,49; vmovdqu [r14+{64*h}],ymm4; vmovdqu [r14+{64*h+32}],ymm5')
I('lea r14,[r11+2*r10+64]; mov [r14-2],dx; mov rax,[rsp+0x30]; cmp r12,[rax]; jae RECX')
L('RECR'); I('jmp REC2')
# ---- the list: live entries packed to the left, 32 places a turn
def half(b,a0,a1,off):
    I(f'vmovq xmm1,qword ptr [r10+{a0}*8]; vmovhps xmm1,xmm1,qword ptr [r11+{a1}*8]; vmovdqa xmm2,[rsi+{off}]; vpshufb xmm2,xmm2,xmm1; vmovq qword ptr [rdi],xmm2; add rdi,[r13+{a0}*8]; vmovhps qword ptr [rdi],xmm2; add rdi,[r13+{a1}*8]')
MX=F['M']-F['X']
L('B32',True); I(f'vmovdqa ymm0,[rsi+{MX}]; vmovdqa [rsi+{MX}],ymm15; vpmovmskb eax,ymm0; movzx ecx,al; movzx edx,ah; shr eax,16; movzx r8d,al; movzx eax,ah')
half('B','rcx','rdx',0); half('B','r8','rax',16); I('add rsi,32; cmp rsi,rbx; jb B32')
L('B16'); I(f'vmovdqa xmm0,[rsi+{MX}]; vmovdqa [rsi+{MX}],xmm15; vpmovmskb eax,xmm0; movzx ecx,al; movzx edx,ah'); half('B','rcx','rdx',0)
L('N32',True); I(f'vpcmpeqb ymm0,ymm15,[rsi+{MX}]; vpmovmskb eax,ymm0; movzx ecx,al; movzx edx,ah; shr eax,16; movzx r8d,al; movzx eax,ah')
half('B','rcx','rdx',0); half('B','r8','rax',16); I('add rsi,32; cmp rsi,rbx; jb N32')
L('N16'); I(f'vpcmpeqb xmm0,xmm15,[rsi+{MX}]; vpmovmskb eax,xmm0; movzx ecx,al; movzx edx,ah'); half('B','rcx','rdx',0)
L('WN'); I('mov rsi,[rsp+0x48]; mov rdi,[rsp+0x50]; mov r8,[rsp+0x58]; add rdi,64; mov [rsp+0x50],rdi; mov [rsp+0x48],rsi; lea r9,[r8+64]; cmp rdi,[rsp+0x60]; jb X_NOP')
L('BT',True); I('\n'.join(['mov rax,[rsp+0x100]; lea rcx,[rax+64]; add rdx,rcx; cmp rdx,[rsp+0x108]; mov [rsp+0x108],rdx']*10))
# ---- fused: 8 literals of a window and one move over a tile of 8 rows of the next batch
for cl in (1,2):
  for cv in ('a','b'):
    p=f'F{cl}{cv}'; L(p,True)
    for i in range(8):
        I(f'movzx eax,'+(f'byte ptr [rsi+{i}]' if cl==1 else f'word ptr [rsi+{2*i}]')+f'; movzx ecx,byte ptr [rbp+rax]; mov byte ptr [rbp+rax+{F["M"]-F["X"]}],r15b; mov byte ptr [r8+{i}],cl')
        if i==0: I('vmovdqa ymm15,[rbx]')
        k=i
        if cl==1: I(f'vpcmpgtb ymm14,ymm15,ymm{k}; vpaddb ymm{k},ymm{k},ymm14')
        else: I(f'vpaddsb ymm14,ymm15,'+(f'ymm{8+k}' if k<6 else f'[rsp+{F["OFF"]+32*k}]')+f'; vpcmpgtb ymm14,ymm14,ymm{k}; vpaddb ymm{k},ymm{k},ymm14')
        if cv=='a': I(f'movzx edx,byte ptr [rdi+{i}]; add [rsp+rcx*4+{F["CNT"]}],edx')
        else: I(f'mov edx,[rsp+rcx*4+{F["CNT"]}]; add edx,[rdi+{4*i}]; mov [rsp+rcx*4+{F["CNT"]}],edx')
    I(f'add rsi,{8*cl}; add rdi,{8 if cv=="a" else 32}; add r8,8; sub rbx,32; cmp r8,r9; jb {p}')
L('FL',True) # a tile's rows in and out around a window
for k in range(8): I(f'vmovdqa ymm{k},[rsi+{32*k}]')
for k in range(6): I(f'vmovdqa ymm{8+k},[rsi+{2048+32*k}]')
L('FS')
for k in range(8): I(f'vmovdqa [rdi+{32*k}],ymm{k}')

# ==== third form: a list entry is 32 bits, the rows of its byte so far above the byte itself
KE=F['K0']-F['E0']
L('WS',True)
for k in range(4): I(f'vbroadcasti128 ymm0,[rdi+{16*k}]; vpaddb ymm3,ymm3,ymm3; vpshufb ymm1,ymm0,ymm12; vpshufb ymm2,ymm0,ymm13; vmovdqa [rsp+{F["WS"]+64*k}],ymm1; vmovdqa [rsp+{F["WS"]+64*k+32}],ymm2'.replace('vpaddb ymm3,ymm3,ymm3; ',''))
for cl in (1,2):
    ld=lambda i: (f'byte ptr [rsi+{i}]' if cl==1 else f'word ptr [rsi+{2*i}]')
    L(f'D{cl}',True)
    for i in range(16): I(f'movzx eax,{ld(i)}; mov ecx,[rbp+rax*4]; add ecx,[rsp+{F["WS"]}+rdi+{4*i}]; mov byte ptr [r10+rax],r15b; mov [r8+{4*i}],ecx')
    I(f'add rsi,{16*cl}; add rdi,64; add r8,64; cmp r8,r9; jb D{cl}')
    L(f'G{cl}',True)
    for i in range(8):
        I(f'movzx eax,{ld(i)}; mov ecx,[rbp+rax*4]; add ecx,[rsp+{F["WS"]}+rdi+{4*i}]; mov byte ptr [r10+rax],r15b; mov [r8+{4*i}],ecx')
        if i==0: I('vmovdqa ymm15,[rbx]')
        k=i
        if cl==1: I(f'vpcmpgtb ymm14,ymm15,ymm{k}; vpaddb ymm{k},ymm{k},ymm14')
        else: I(f'vpaddsb ymm14,ymm15,'+(f'ymm{8+k}' if k<6 else f'[rsp+{F["OFF"]+32*k}]')+f'; vpcmpgtb ymm14,ymm14,ymm{k}; vpaddb ymm{k},ymm{k},ymm14')
    I(f'add rsi,{8*cl}; add rdi,32; add r8,32; sub rbx,32; cmp r8,r9; jb G{cl}')
# the window's entries to the stream, the window before's
L('RC',True)
for k in range(8): I(f'vmovdqu ymm0,[r8+{32*k}]; vmovdqu [r14+{32*k}],ymm0')
I('add r14,256; mov rax,[rsp+0x30]; cmp r12,[rax]; jae RLX')
L('RC2'); I('mov rsi,[rsp+0x48]')
# or 16-bit records from them
L('RR',True)
for h in range(2):
    I(f'vpand ymm0,ymm15,[r8+{128*h}]; vpand ymm1,ymm15,[r8+{128*h+32}]; vpand ymm2,ymm15,[r8+{128*h+64}]; vpand ymm3,ymm15,[r8+{128*h+96}]; vpackusdw ymm0,ymm0,ymm1; vpackusdw ymm2,ymm2,ymm3; vpackuswb ymm0,ymm0,ymm2; vpermd ymm0,ymm14,ymm0')
    I(f'vmovdqu ymm1,[rdi+{32*h}]; vpunpcklbw ymm2,ymm1,ymm0; vpunpckhbw ymm3,ymm1,ymm0; vperm2i128 ymm4,ymm2,ymm3,32; vperm2i128 ymm5,ymm2,ymm3,49; vmovdqu [r14+{64*h}],ymm4; vmovdqu [r14+{64*h+32}],ymm5')
I('add r14,128; mov rax,[rsp+0x30]; cmp r12,[rax]; jae RLX')
L('RR2'); I('mov rsi,[rsp+0x48]')
L('RLX'); I("""mov rcx,[rax]; add rax,12; mov [rsp+0x30],rax; sub rcx,r12; mov edx,[r8+4*rcx]; mov r10d,[rax-4]; sub r10d,127; mov r9d,r10d; shl r9d,8; vmovd xmm0,edx; vpbroadcastd ymm0,xmm0; lea r11,[r14+4*rcx-252]; mov rax,r10; imul rax,rax,0x204082; shr rax,28; sub [rsp+0x50],rax; jb X_NOP""")
L('RCP'); I('vmovdqu [r11],ymm0; vpaddd ymm0,ymm0,ymm1; add r11,32; sub r10d,1016; ja RCP')
L('RCQ'); I('add [rbp+rcx*4],r9d')
for k in range(8): I(f'vmovdqu ymm0,[r8+{32*k}]; vmovdqu [r14+{32*k}],ymm0')
I('lea r14,[r11+4*r10+64]; mov rax,[rsp+0x30]; cmp r12,[rax]; jae RLX')
L('RCR'); I('jmp RC2')
# the list, 32 places a turn: 8 at once by a lane-crossing shuffle, its indices 3 bits each from a 1 KiB table
def q8(a,off): I(f'vpbroadcastd ymm1,dword ptr [r10+{a}*4]; vpsrlvd ymm1,ymm1,ymm14; vpermd ymm1,ymm1,[rsi+{off}]; vmovdqu [rdi],ymm1; add rdi,[r13+{a}*8]')
L('Q32',True); I('vpcmpeqb ymm0,ymm15,[rbx]; vpmovmskb eax,ymm0; movzx ecx,al; movzx edx,ah; shr eax,16; movzx r8d,al; movzx eax,ah')
for k,a in enumerate(('rcx','rdx','r8','rax')): q8(a,32*k)
I('add rsi,128; add rbx,32; cmp rbx,r9; jb Q32')
L('Q16'); I('vpcmpeqb xmm0,xmm15,[rbx]; vpmovmskb eax,xmm0; movzx ecx,al; movzx edx,ah')
for k,a in enumerate(('rcx','rdx')): q8(a,32*k)
L('WN3'); I('mov rsi,[rsp+0x48]; mov rdi,[rsp+0x50]; mov r8,[rsp+0x58]; add rdi,64; mov [rsp+0x50],rdi; mov [rsp+0x48],rsi; xchg rbp,r11; inc r15b; cmp rdi,[rsp+0x60]; jb X_NOP')
L('SU',True); I('vpsadbw ymm1,ymm15,[rsi]; vpaddq ymm0,ymm0,ymm1; vpsadbw ymm1,ymm15,[rsi+32]; vpaddq ymm0,ymm0,ymm1; add rsi,64; cmp rsi,rdx; jb SU')
# ==== the table's fill: as shipped, and from entries, last run first
L('FO',True); I('mov rsi,r9; movzx r10d,word ptr [rdi]; movzx r11d,r10b; shr r10d,8; mov ebx,[rcx+r10*4]; add r9,r11; add r11d,ebx; mov [rcx+r10*4],r11d; shl ebx,8; or ebx,r10d; vmovd xmm2,ebx; vpbroadcastd ymm2,xmm2; vpaddd ymm2,ymm2,ymm0')
L('FO1',True); I('vmovdqu [rax+rsi*4],ymm2; add rsi,8; vpaddd ymm2,ymm2,ymm1; cmp rsi,r9; jb FO1')
L('FO2'); I('add rdi,2; cmp rdi,rdx; jne FO')
for wide in (8,16):
    p=f'N{wide}_'
    L(p,True)
    for i in range(4):
        L(f'{p}{i}'); I(f'movzx eax,byte ptr [rdi-{i+1}]; movzx ecx,byte ptr [rsi-{4*i+4}]; vpbroadcastd ymm1,dword ptr [rsi-{4*i+4}]; vpbroadcastd ymm2,dword ptr [r8+rcx*4]; vpaddd ymm1,ymm1,ymm2; vpaddd ymm2,ymm1,ymm15; vmovdqu [rbx+rdx*4-32],ymm2'+('; vpaddd ymm2,ymm1,ymm14; vmovdqu [rbx+rdx*4-64],ymm2' if wide==16 else '')+f'; sub rdx,rax; cmp eax,{wide}; ja {p}{i}X')
    L(p+'9'); I(f'sub rdi,4; sub rsi,16; cmp rdi,r9; ja {p}')
    for i in range(4):
        L(f'{p}{i}X'); I('lea rcx,[rdx+rax]; '+('vpaddd ymm2,ymm1,ymm14; ' if wide==8 else 'vpaddd ymm2,ymm1,ymm12; ')+f'sub rcx,{wide}')
        L(f'{p}{i}Y'); I(f'vmovdqu [rbx+rcx*4-32],ymm2; vpaddd ymm2,ymm2,ymm13; sub rcx,8; cmp rcx,rdx; jg {p}{i}Y')
        L(f'{p}{i}Z'); I(f'jmp {p}'+(str(i+1) if i<3 else '9'))

for wide in (8,16):
    p=f'M{wide}_'
    L(p,True)
    for i in range(4):
        L(f'{p}{i}'); I(f'movzx eax,byte ptr [rdi+{i}]; movzx ecx,byte ptr [rsi+{4*i}]; vpbroadcastd ymm1,dword ptr [rsi+{4*i}]; vpbroadcastd ymm2,dword ptr [r8+rcx*4]; vpaddd ymm1,ymm1,ymm2; vpaddd ymm2,ymm1,ymm15; vmovdqu [rbx+rdx*4],ymm2'+('; vpaddd ymm2,ymm1,ymm14; vmovdqu [rbx+rdx*4+32],ymm2' if wide==16 else '')+f'; add rdx,rax; cmp eax,{wide}; ja {p}{i}X')
    L(p+'9'); I(f'add rdi,4; add rsi,16; cmp rdi,r9; jb {p}')
    for i in range(4):
        L(f'{p}{i}X'); I('mov rcx,rdx; sub rcx,rax; '+('vpaddd ymm2,ymm1,ymm14; ' if wide==8 else 'vpaddd ymm2,ymm1,ymm12; ')+f'add rcx,{wide}')
        L(f'{p}{i}Y'); I(f'vmovdqu [rbx+rcx*4],ymm2; vpaddd ymm2,ymm2,ymm13; add rcx,8; cmp rcx,rdx; jl {p}{i}Y')
        L(f'{p}{i}Z'); I(f'jmp {p}'+(str(i+1) if i<3 else '9'))

# ==== the rank-writing form: a list entry is its byte's queue cursor
for fu in (0,1):
    p='HG' if fu else 'HP'; n=8 if fu else 16
    L(p,True)
    for i in range(n):
        I(f'movzx eax,byte ptr [rsi+{i}]; mov ecx,[rbp+rax*4]; vmovdqu [r11+rcx*2],ymm13; add ecx,[rsp+{F["WS"]}+rdi+{4*i}]; vpbroadcastw ymm12,word ptr [r14+{4*i}]; mov byte ptr [r10+rax],r15b; mov [r8+{4*i}],ecx; vpaddw ymm13,ymm13,ymm12')
        if fu:
            if i==0: I('vmovdqa ymm15,[rbx]')
            I(f'vpcmpgtb ymm14,ymm15,ymm{i}; vpaddb ymm{i},ymm{i},ymm14')
    I(f'add rsi,{n}; add rdi,{4*n}; add r14,{4*n}; add r8,{4*n}; '+('sub rbx,32; ' if fu else '')+f'cmp r8,r9; jb {p}')
L('RM',True); I('vpsadbw ymm1,ymm15,[rsi]; vpsadbw ymm2,ymm15,[rsi+32]; vpaddq ymm1,ymm1,ymm2; vextracti128 xmm2,ymm1,1; vpaddq xmm1,xmm1,xmm2; vpunpckhqdq xmm2,xmm1,xmm1; vpaddq xmm1,xmm1,xmm2; vpbroadcastd ymm1,xmm1; vpsubd ymm1,ymm14,ymm1; vpxor ymm3,ymm3,ymm3')
L('RM1',True); I('vpand ymm2,ymm13,[rdi]; vpcmpgtd ymm2,ymm2,ymm1; vpor ymm3,ymm3,ymm2; add rdi,32; cmp rdi,rdx; jb RM1')
L('RM2'); I('vpmovmskb eax,ymm3; test eax,eax; jne RMX')
L('RMX'); I('mov rax,[rsp+0x20]; cmp rax,[rsp+0x24]; je X_NOP')
L('RMY'); I("""lea edx,[rax+1]; mov [rsp+0x20],edx; mov ecx,[rdi]; mov ebx,ecx; and ebx,1023; shr ecx,10; mov [rsp+rcx*4+0x7000],ebx; mov [rsp+rcx*4+0x7800],eax; shl eax,10; mov [rdi],eax; mov eax,[rsp+0x20]; mov [rsp+0x28],eax; mov ecx,[rsp+0x2c]; add ecx,ebx; mov [rsp+0x2c],ecx
  vpand ymm2,ymm13,[rdi]; vpcmpgtd ymm2,ymm2,ymm1; vpmovmskb eax,ymm2; test eax,eax; jne RMX""")
L('RMZ'); I('jmp RM2')

L('FW',True); I('mov rsi,r9; movzx r10d,word ptr [rdi]; movzx r11d,r10b; shr r10d,8; mov ebx,[rcx+r10*4]; add r9,r11; mov r12d,r11d; add r11d,ebx; mov [rcx+r10*4],r11d; shl ebx,8; or ebx,r10d; vmovd xmm2,ebx; vpbroadcastd ymm2,xmm2; vpaddd ymm3,ymm2,ymm0; vmovdqu [rax+rsi*4],ymm3; vpaddd ymm3,ymm2,ymm4; vmovdqu [rax+rsi*4+32],ymm3; cmp r12d,16; ja FWX')
L('FW2'); I('add rdi,2; cmp rdi,rdx; jne FW')
L('FWX'); I('add rsi,16; vpaddd ymm2,ymm2,ymm5')
L('FWY',True); I('vmovdqu [rax+rsi*4],ymm2; add rsi,8; vpaddd ymm2,ymm2,ymm1; cmp rsi,r9; jb FWY')
L('FWZ'); I('jmp FW2')

# ==== check-0: the table written in the window loop (the list's entry is the row's own), trace of the next batch inside
L('WV',True)
for k in range(4): I(f'vbroadcasti128 ymm0,[rdi+{16*k}]; vpshufb ymm1,ymm0,ymm12; vpshufb ymm2,ymm0,ymm13; vmovdqa [rsp+{F["WS"]+64*k}],ymm1; vmovdqa [rsp+{F["WS"]+64*k+32}],ymm2; vpshufb ymm1,ymm0,ymm14; vpshufb ymm2,ymm0,ymm15; vmovdqa [rsp+{F["WQ"]+64*k}],ymm1; vmovdqa [rsp+{F["WQ"]+64*k+32}],ymm2')
I('mov rax,[rsp+0x30]; cmp r12,[rax]; jae X_NOP')
L('WP'); I('mov rcx,[rax]; add rax,12; mov [rsp+0x30],rax; sub rcx,r12; mov r10d,[rax-4]; mov [rsp+rcx*4+0x1000],r10d; shl r10d,8; mov [rsp+rcx*4+0x1100],r10d; cmp r12,[rax]; jae WP')
for cl in (1,2):
  for fu in (0,1):
    ld=lambda i: (f'byte ptr [rsi+{i}]' if cl==1 else f'word ptr [rsi+{2*i}]')
    L(f"{('XG','XF')[fu]}{cl}",True)
    I('mov [r13],rdx; add r13,8')
    for i in range(8):
        I(f'movzx eax,{ld(i)}; vpbroadcastd ymm12,dword ptr [rbp+rax*4]; mov byte ptr [r10+rax],r15b; vpaddd ymm14,ymm12,ymm13; vmovdqu [rdx],ymm14; vpaddd xmm12,xmm12,[rsp+{F["WS"]}+rdi+{4*i}]; mov ecx,[rsp+{F["WQ"]}+rdi+{4*i}]; lea rdx,[rdx+rcx*4]; vmovd dword ptr [r8+{4*i}],xmm12')
        if fu:
            if i==0: I('vmovdqa ymm15,[rbx]')
            if cl==1: I(f'vpcmpgtb ymm14,ymm15,ymm{i}; vpaddb ymm{i},ymm{i},ymm14')
            else: I(f'vpaddsb ymm14,ymm15,'+(f'ymm{8+i}' if i<4 else f'[rsp+{F["OFF"]+32*i}]')+f'; vpcmpgtb ymm14,ymm14,ymm{i}; vpaddb ymm{i},ymm{i},ymm14')
    I(f'add rsi,{8*cl}; add rdi,32; add r8,32; '+('sub rbx,32; ' if fu else '')+f"cmp r8,r9; jb {('XG','XF')[fu]}{cl}")
# runs over 8 rows of the window: the last 8 rows; over 16 the rows between
L('H0'); I('vmovdqu ymm0,[rsi]; vpcmpgtb ymm0,ymm0,ymm13; vpmovmskb eax,ymm0; vmovdqu ymm0,[rsi+32]; vpcmpgtb ymm0,ymm0,ymm13; vpmovmskb ecx,ymm0; shl rcx,32; or rax,rcx; je H9')
L('H1',True); I("""tzcnt rcx,rax; blsr rax,rax; mov edx,ecx; shr edx,3
mov rdi,[rsp+rdx*8+0x900]; mov rbp,[rsi+rdx*8]; lea r8d,[rcx*8]; and r8d,56; bzhi rbp,rbp,r8; vmovq xmm0,rbp; vpsadbw xmm0,xmm0,xmm12; vmovd ebp,xmm0
lea rdi,[rdi+rbp*4]; mov edx,[rsp+rcx*4+0x600]; vpbroadcastd ymm0,[rdi]; vpaddd ymm0,ymm0,ymm15
mov ebp,edx; shl ebp,8; vmovd xmm2,ebp; vpbroadcastd ymm2,xmm2; vpaddd ymm2,ymm2,ymm0; vmovdqu [rdi+rdx*4-32],ymm2
cmp edx,16; ja H3""")
L('H2'); I('test rax,rax; jne H1')
L('H3'); I('add rdi,32; sub edx,8; vpaddd ymm1,ymm0,ymm10')
L('H4',True); I('vmovdqu [rdi],ymm1; vpaddd ymm1,ymm1,ymm10; add rdi,32; sub edx,8; cmp edx,8; ja H4')
L('H5'); I('jmp H2')
# the same without the branch at 16: a store at row min(8, w - 8), the branch at 24
L('I1',True); I("""tzcnt rcx,rax; blsr rax,rax; mov edx,ecx; shr edx,3
mov rdi,[rsp+rdx*8+0x900]; mov rbp,[rsi+rdx*8]; lea r8d,[rcx*8]; and r8d,56; bzhi rbp,rbp,r8; vmovq xmm0,rbp; vpsadbw xmm0,xmm0,xmm12; vmovd ebp,xmm0
lea rdi,[rdi+rbp*4]; mov edx,[rsp+rcx*4+0x600]; vpbroadcastd ymm0,[rdi]; vpaddd ymm0,ymm0,ymm15; lea ecx,[rdx-8]; cmp ecx,8; cmova ecx,r14d; mov r9d,ecx; shl r9d,8; vmovd xmm1,r9d; vpbroadcastd ymm1,xmm1; vpaddd ymm1,ymm1,ymm0; vmovdqu [rdi+rcx*4],ymm1
mov ebp,edx; shl ebp,8; vmovd xmm2,ebp; vpbroadcastd ymm2,xmm2; vpaddd ymm2,ymm2,ymm0; vmovdqu [rdi+rdx*4-32],ymm2
cmp edx,24; ja I3""")
L('I2'); I('test rax,rax; jne I1')
L('I3'); I('add rdi,64; sub edx,16; vpaddd ymm1,ymm0,ymm10')
L('I4',True); I('vmovdqu [rdi],ymm1; vpaddd ymm1,ymm1,ymm10; add rdi,32; sub edx,8; cmp edx,8; ja I4')
L('I5'); I('jmp I2')
L('H9'); I('nop')
L('END'); I('nop')
open('k.s','w').write('\n'.join(o)+'\n')
