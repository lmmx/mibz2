# Writes the instruction lists of A1's phases (for the pricing model only; nothing here is run)
o=[]
def L(name,align=True):
    if align: o.append('.p2align 5')
    o.append(name+':')
def I(*x): o.extend('    '+y for s in x for y in s.split('\n') if y.strip())
F=dict(LISTS=0x40,V=0x800,W16=0x940,OFFS=0xB40,FO=0xD40,LOG=0xF40,CUR=0x1300,END=0x1700,DONE=0x1B00,THICK=0x1F00,TR=0x2300,
       DM=0x2700,SM=0x2740,WL=0x2780,REST=0x2840,TMP=0x2880,MISC=0x28C0,SW=0x2900,FIFO=0x2F00,C16=0x3400,TOK=0x5400,LAB=0x5600,CUR8=0x5800,END8=0x6000,W2=0x6800,LOG2=0x6A00)
import json; json.dump(F,open('frame.json','w'))
o.append('.intel_syntax noprefix\n.text')
# ---------------- S
L('S_SETUP')
for r,k in ((8,0),(9,32),(10,64),(11,96),(12,128),(13,160)): I(f'vmovdqa ymm{r},[r8+{0x1000+k}]')
I('mov r15,[r8+0x10c0]',f'lea r14,[rsp+{F["SW"]}]','mov ecx,32','xor r12d,r12d')
L('S_ITER')
I('vpminub ymm0,ymm8,[rsi+1]','vpminub ymm1,ymm8,[rsi+2]','vpminub ymm2,ymm8,[rsi+3]','vpminub ymm3,ymm8,[rsi+4]',
  'vpsllw ymm1,ymm1,2','vpsllw ymm3,ymm3,2','vpor ymm0,ymm0,ymm1','vpor ymm2,ymm2,ymm3',
  'vpshufb ymm1,ymm9,ymm0','vpshufb ymm0,ymm10,ymm0','vpshufb ymm2,ymm11,ymm2','vpand ymm0,ymm0,ymm2','vpaddb ymm0,ymm0,ymm1',
  'vpsubusb ymm3,ymm8,[rsi+5]','vpminub ymm3,ymm3,ymm13','vpaddb ymm3,ymm3,ymm0','vpcmpgtb ymm3,ymm3,ymm12','vpandn ymm0,ymm3,ymm0',
  'vpminub ymm4,ymm8,[rsi]','vpcmpeqb ymm4,ymm4,ymm8','vpmovmskb eax,ymm4','vpand ymm3,ymm3,ymm4','vpmovmskb r13d,ymm3',
  'vpunpcklbw ymm1,ymm0,[rsi]','vpunpckhbw ymm2,ymm0,[rsi]',
  'pdep rax,rax,r15',f'mov [rsp+{F["TMP"]}],rax',
  f'movzx eax,word ptr [rsp+{F["TMP"]}]',f'movzx edx,word ptr [rsp+{F["TMP"]+2}]',f'movzx r10d,word ptr [rsp+{F["TMP"]+4}]',f'movzx r11d,word ptr [rsp+{F["TMP"]+6}]',
  'vmovdqa xmm3,[r8+rax]','vinserti128 ymm3,ymm3,[r8+r10],1','vpshufb ymm1,ymm1,ymm3',
  'vmovdqa xmm4,[r8+rdx]','vinserti128 ymm4,ymm4,[r8+r11],1','vpshufb ymm2,ymm2,ymm4',
  'popcnt eax,eax','popcnt edx,edx','popcnt r10d,r10d','popcnt r11d,r11d',
  'vmovdqu [rdi],xmm1','lea rdi,[rdi+2*rax]','vmovdqu [rdi],xmm2','lea rdi,[rdi+2*rdx]','vextracti128 [rdi],ymm1,1','lea rdi,[rdi+2*r10]','vextracti128 [rdi],ymm2,1','lea rdi,[rdi+2*r11]',
  'mov [r14],r13','mov [r14+8],rsi','lea rax,[r14+16]','test r13d,r13d','cmovnz r14,rax','popcnt r13d,r13d','add r12d,r13d',
  'add rsi,32','dec ecx','jnz S_ITER')
# ---------------- strips, symbol side: widths of long runs in order
L('SY_SETUP'); I('test r12d,r12d','jz SY_END',f'lea r14,[rsp+{F["SW"]}]','mov rbx,[r14]','mov rsi,[r14+8]')
L('SY_ITER')
I('tzcnt rax,rbx','lea r13,[r14+16]','blsr rbx,rbx','vpminub ymm1,ymm8,[rsi+rax+1]','cmovz rbx,[r13]','cmovz rsi,[r13+8]','cmovz r14,r13',
  'vpcmpeqb ymm2,ymm1,ymm8','vpcmpeqb ymm1,ymm1,ymm13','vpmovmskb ecx,ymm2','vpmovmskb edx,ymm1','tzcnt ecx,ecx','bzhi edx,edx,ecx','bts edx,ecx',
  'cmp ecx,22','jae BAD','mov [r9],edx','add r9,4','dec r12d','jnz SY_ITER')
L('SY_END',False); I('nop')
# ---------------- the chunk's loop over windows
L('W_TEST'); I('mov rax,rdi','sub rax,r10','cmp rax,448','jb W_DONE')
L('W_DONE'); I('jmp CARRY')
L('CARRY'); I('vmovdqu ymm0,[r10]','vmovdqa [r11],ymm0','add r10,32','add r11,32','cmp r10,rdi','jb CARRY')
# ---------------- PREP
L('P_SETUP')
for r,k in ((8,0),(9,32),(10,64),(11,96),(12,128)): I(f'vmovdqa ymm{r},[r8+{k}]')
I('vpxor ymm13,ymm13,ymm13','vpxor ymm14,ymm14,ymm14',f'lea rdx,[rsp+{F["OFFS"]}]',f'lea rcx,[rsp+{F["DM"]}]','lea r9,[r8+448]')
def prep(tok):
    I('vmovdqu ymm0,[rsi]','vmovdqu ymm1,[rsi+32]','vpsrlw ymm2,ymm0,8','vpsrlw ymm3,ymm1,8',
      'vpminuw ymm4,ymm2,ymm8','vpminuw ymm5,ymm3,ymm8','vpmaddwd ymm4,ymm4,ymm9','vpmaddwd ymm5,ymm5,ymm9','vmovdqa [rdx],ymm4','vmovdqa [rdx+32],ymm5',
      'vpcmpgtw ymm4,ymm2,ymm10','vpcmpgtw ymm5,ymm3,ymm10')
    if tok: I('vpand ymm6,ymm4,[r8+0x400]','vpand ymm7,ymm5,[r8+0x420]',f'vmovdqa [rdx+{F["TOK"]-F["OFFS"]}],ymm6',f'vmovdqa [rdx+{F["TOK"]-F["OFFS"]+32}],ymm7')
    I('vpacksswb ymm4,ymm4,ymm5','vpermq ymm4,ymm4,0xd8','vpmovmskb eax,ymm4','mov [rcx],eax',
      'vpcmpgtw ymm2,ymm2,ymm11','vpcmpgtw ymm3,ymm3,ymm11','vpslld ymm2,ymm2,16','vpslld ymm3,ymm3,16','vpaddw ymm2,ymm2,[r8+0x200]','vpaddw ymm3,ymm3,[r8+0x220]',
      f'vmovdqa [rdx+{F["FO"]-F["OFFS"]}],ymm2',f'vmovdqa [rdx+{F["FO"]-F["OFFS"]+32}],ymm3',
      'vpand ymm0,ymm0,ymm12','vpand ymm1,ymm1,ymm12',f'vmovdqa [rdx+{F["W16"]-F["OFFS"]}],ymm0',f'vmovdqa [rdx+{F["W16"]-F["OFFS"]+32}],ymm1',
      'vpaddw ymm14,ymm14,ymm0','vpaddw ymm14,ymm14,ymm1','vpcmpeqw ymm0,ymm0,ymm13','vpcmpeqw ymm1,ymm1,ymm13',
      'vpacksswb ymm0,ymm0,ymm1','vpermq ymm0,ymm0,0xd8','vpmovmskb eax,ymm0',f'mov [rcx+{F["SM"]-F["DM"]}],eax',
      'add rsi,64','add rdx,64','add rcx,4','add r8,64')
L('P_ITER'); prep(False); I('cmp r8,r9','jne P_ITER')
L('P2_ITER'); prep(False)
o[-4:-4]=['    '+x for x in ('vpand ymm0,ymm12,[rsi]','vpand ymm1,ymm12,[rsi+32]','vpaddw ymm0,ymm0,ymm0','vpaddw ymm1,ymm1,ymm1',f'vmovdqa [rdx+{F["W2"]-F["OFFS"]}],ymm0',f'vmovdqa [rdx+{F["W2"]-F["OFFS"]+32}],ymm1')]
I('cmp r8,r9','jne P2_ITER')
L('PT_ITER'); prep(True); I('cmp r8,r9','jne PT_ITER')
# the plain variant's: widths, strips, total
L('PP_ITER'); I('vmovdqu ymm0,[rsi]','vmovdqu ymm1,[rsi+32]','vpand ymm0,ymm0,ymm12','vpand ymm1,ymm1,ymm12','vmovdqa [rdx],ymm0','vmovdqa [rdx+32],ymm1',
      'vpaddw ymm14,ymm14,ymm0','vpaddw ymm14,ymm14,ymm1','vpcmpeqw ymm0,ymm0,ymm13','vpcmpeqw ymm1,ymm1,ymm13','vpacksswb ymm0,ymm0,ymm1','vpermq ymm0,ymm0,0xd8','vpmovmskb eax,ymm0','mov [rcx],eax',
      'add rsi,64','add rdx,64','add rcx,4','cmp rsi,r9','jne PP_ITER')
# total, epoch and room for every byte
L('G_SETUP'); I('vpmaddwd ymm14,ymm14,ymm9','vextracti128 xmm0,ymm14,1','vpaddd xmm0,xmm0,xmm14','vpshufd xmm1,xmm0,0x4e','vpaddd xmm0,xmm0,xmm1','vpshufd xmm1,xmm0,0xb1','vpaddd xmm0,xmm0,xmm1','vmovd eax,xmm0','vpbroadcastd ymm0,xmm0',
   f'movzx ecx,word ptr [rsp+{F["MISC"]}]','add ecx,eax','cmp ecx,65536','jae EPOCH',f'mov [rsp+{F["MISC"]}],ecx',f'lea rdx,[rsp+{F["CUR"]}]',f'lea rcx,[rsp+{F["CUR"]+0x140}]')
L('G_ITER'); I('vpaddd ymm1,ymm0,[rdx]','vpaddd ymm2,ymm0,[rdx+32]',f'vpcmpgtd ymm1,ymm1,[rdx+{F["END"]-F["CUR"]}]',f'vpcmpgtd ymm2,ymm2,[rdx+{F["END"]-F["CUR"]+32}]','vpor ymm1,ymm1,ymm2','vptest ymm1,ymm1','jnz RELINK','add rdx,64','cmp rdx,rcx','jne G_ITER')
L('G8_ITER')
for k in range(4): I(f'vpaddq ymm{k+1},ymm0,[rdx+{32*k}]',f'vpcmpgtq ymm{k+1},ymm{k+1},[rdx+{F["END8"]-F["CUR8"]+32*k}]')
I('vpor ymm1,ymm1,ymm2','vpor ymm3,ymm3,ymm4','vpor ymm1,ymm1,ymm3','vptest ymm1,ymm1','jnz RELINK','sub rdx,-128','cmp rdx,rcx','jne G8_ITER')
L('EPOCH'); I('nop')
L('BAD'); I('nop')
L('RELINK'); I(*(['mov eax,[rsp+0x1300]','add eax,1','mov [rsp+0x1300],eax']*12)); I('jmp L_SETUP')
# ---------------- L
L('L_SETUP'); I('vmovdqa xmm0,[rsp+0x30]',f'lea r9,[rsp+{F["OFFS"]}]',f'lea r8,[rsp+{F["LISTS"]}]',f'lea rcx,[rsp+{F["LISTS"]+1792}]')
def lloop(name,form):
    L(name)
    for p in range(8):
        I(f'mov eax,[r9+{4*p}]',f'vpshufb xmm0,xmm0,[r11+rax-544]')
        if form=='max': I(f'vpmaxub xmm0,xmm0,[r10+{16*p}]')
        else: I(f'vmovd xmm1,[r9+{4*p+F["TOK"]-F["OFFS"]}]','vpor xmm0,xmm0,xmm1')
        I(f'vmovdqa [r8+{16*p}],xmm0')
        if form=='draft': I(f'vmovd [r10+{2*p}],xmm0')
    I('add r9,32'); 
    if form=='max': I('sub r10,-128')
    if form=='draft': I('add r10,16')
    I('sub r8,-128','cmp r8,rcx','jne '+name)
lloop('LM_ITER','max'); lloop('LO_ITER','or'); lloop('LD_ITER','draft')
# ---------------- deep literals: the list of non-empty words, then one literal a turn
def wl(name,src,nw,jz):
    L(name); I(f'lea r14,[rsp+{F["WL"]}]','xor r12d,r12d')
    for k in range(nw):
        I(f'mov rax,[rsp+{F[src]+8*k}]','mov [r14],rax',f'mov qword ptr [r14+8],{64*k}','lea rcx,[r14+16]','test rax,rax','cmovnz r14,rcx','popcnt rax,rax','add r12,rax')
    I(f'lea r14,[rsp+{F["WL"]}]','mov rbx,[r14]','mov rsi,[r14+8]','test r12d,r12d','jz '+jz)
wl('D_SETUP','DM',4,'D_END'); wl('D1_SETUP','DM',1,'D_END')
L('D_ITER')
I('tzcnt rax,rbx','add eax,esi','lea r13,[r14+16]','blsr rbx,rbx','cmovz rbx,[r13]','cmovz rsi,[r13+8]','cmovz r14,r13',
  'movzx edx,byte ptr [r10+2*rax+1]',f'movzx ecx,word ptr [rsp+2*rax+{F["FO"]}]',f'movzx ecx,byte ptr [rsp+rcx]',f'movzx ecx,byte ptr [rsp+rcx+{F["V"]}]',
  'cmp edx,33','jae D_SLOW')
L('D_REST',False)
I(f'vmovdqa [rsp+{F["REST"]}],xmm0',f'movzx r8d,byte ptr [rsp+rdx+{F["REST"]-17}]','shl edx,4','vpshufb xmm0,xmm0,[r11+rdx-272]','vmovd xmm1,ecx','vpor xmm0,xmm0,xmm1')
L('D_TAIL',False)
I('neg rax',f'mov [rsp+rax+{F["V"]+239}],r8b','dec r12d','jnz D_ITER')
L('D_END',False); I('nop')
L('D_SLOW')
I('sub edx,33',f'movzx r8d,byte ptr [r9+rdx]','vmovd xmm2,edx','vpbroadcastb ymm2,xmm2','vpcmpgtb ymm2,ymm2,[r11+512]','vinserti128 ymm3,ymm0,xmm0,1','vmovdqa ymm4,[r9]','vperm2i128 ymm3,ymm4,ymm3,3','vpalignr ymm3,ymm4,ymm3,15','vpblendvb ymm4,ymm4,ymm3,ymm2','cmp edx,32','jae D_SLOWER','vmovdqa [r9],ymm4','vpslldq xmm0,xmm0,1','vmovd xmm1,ecx','vpor xmm0,xmm0,xmm1','jmp D_TAIL')
L('D_SLOWER'); I(*(['vmovdqa ymm4,[r9]','vpaddb ymm5,ymm2,ymm3','vpminub ymm5,ymm5,ymm2','vpcmpeqb ymm5,ymm5,ymm2','vpalignr ymm3,ymm4,ymm3,15','vpblendvb ymm4,ymm4,ymm3,ymm5','vmovdqa [r9],ymm4']*7)); I('jmp D_TAIL')
# ---------------- Q: 16 literals a turn. rP lists, r9 widths, rdx log, rdi queue base, ymm15 ranks
L('Q_SETUP'); I(f'lea r8,[rsp+{F["LISTS"]}]',f'lea r9,[rsp+{F["W16"]}]',f'lea rdx,[rsp+{F["LOG"]}]',f'lea r10,[rsp+{F["LISTS"]+1792}]')
def q(name,form,n=16):
    L(name)
    lab=lambda k: f'[r8+{16*(k>>1)+1+(k&1)}]'
    if form in('byte','lab'):
        for k in range(n):
            if form=='byte': I(f'movzx eax,byte ptr {lab(k)}',f'movzx eax,byte ptr [rsp+rax+{F["V"]}]')
            else: I(f'movzx eax,byte ptr [r8+{k}]')
            I(f'mov ecx,[rsp+4*rax+{F["CUR"]}]','vmovdqu [rdi+2*rcx],ymm15',f'mov [rdx+{4*k}],ecx',f'add cx,[r9+{2*k}]',f'mov [rsp+4*rax+{F["CUR"]}],ecx',f'vpbroadcastw ymm0,[r9+{2*k}]','vpaddw ymm15,ymm15,ymm0')
    if form=='pack':
        for k in range(0,n,2):
            I(f'movzx eax,byte ptr {lab(k)}',f'movzx esi,byte ptr {lab(k+1)}',f'movzx eax,byte ptr [rsp+rax+{F["V"]}]',f'movzx esi,byte ptr [rsp+rsi+{F["V"]}]',
              f'mov ecx,[rsp+4*rax+{F["CUR"]}]',f'mov r11d,[rsp+4*rsi+{F["CUR"]}]','rorx rbx,r11,32','or rbx,rcx',f'mov [rdx+{4*k}],rbx',
              'vmovdqu [rdi+2*rcx],ymm15',f'add cx,[r9+{2*k}]',f'mov [rsp+4*rax+{F["CUR"]}],ecx',f'vpbroadcastw ymm0,[r9+{2*k}]','vpaddw ymm15,ymm15,ymm0',
              'vmovdqu [rdi+2*r11],ymm15',f'add r11w,[r9+{2*k+2}]',f'mov [rsp+4*rsi+{F["CUR"]}],r11d',f'vpbroadcastw ymm0,[r9+{2*k+2}]','vpaddw ymm15,ymm15,ymm0')
    if form=='nolog':
        for k in range(n):
            I(f'movzx eax,byte ptr {lab(k)}',f'movzx eax,byte ptr [rsp+rax+{F["V"]}]',f'mov ecx,[rsp+4*rax+{F["CUR"]}]','vmovdqu [rdi+2*rcx],ymm15',f'add cx,[r9+{2*k}]',f'mov [rsp+4*rax+{F["CUR"]}],ecx',f'vpbroadcastw ymm0,[r9+{2*k}]','vpaddw ymm15,ymm15,ymm0')
    I(f'sub r8,-{8*n}' if form!='lab' else f'add r8,{n}',f'add r9,{2*n}',f'add rdx,{4*n}','cmp r8,r10','jne '+name)
L('QX_ITER')
for k in range(0,16,2):
    I(f'movzx eax,word ptr [r8+{16*(k>>1)+1}]','movzx esi,ah','movzx eax,al',f'movzx eax,byte ptr [rsp+rax+{F["V"]}]',f'movzx esi,byte ptr [rsp+rsi+{F["V"]}]',
      f'mov rcx,[rsp+8*rax+{F["CUR8"]}]',f'mov r11,[rsp+8*rsi+{F["CUR8"]}]','rorx ebx,ecx,16','shrd ebx,r11d,16',f'mov [rdx+{2*k}],ebx',
      'vmovdqu [rcx],ymm15',f'add cx,[r9+{2*k+F["W2"]-F["W16"]}]',f'mov [rsp+8*rax+{F["CUR8"]}],rcx',f'vpbroadcastw ymm0,[r9+{2*k}]','vpaddw ymm15,ymm15,ymm0',
      'vmovdqu [r11],ymm15',f'add r11w,[r9+{2*k+2+F["W2"]-F["W16"]}]',f'mov [rsp+8*rsi+{F["CUR8"]}],r11',f'vpbroadcastw ymm0,[r9+{2*k+2}]','vpaddw ymm15,ymm15,ymm0')
I('sub r8,-128','add r9,32','add rdx,32','cmp r8,r10','jne QX_ITER')
q('QB_ITER','byte'); q('QP_ITER','pack'); q('QL_ITER','lab'); q('QN_ITER','nolog')
# ---------------- tokens to bytes, 32 at a time, 80 tokens (window of 64)
L('TB_ITER')
I('vmovdqa ymm0,[r8]','vpaddusb ymm1,ymm0,ymm8','vpshufb ymm5,ymm9,ymm1')
for k in range(4): I('vpsubb ymm0,ymm0,ymm10','vpaddusb ymm1,ymm0,ymm8' if k<3 else 'vmovdqa ymm1,ymm0',f'vpshufb ymm1,ymm{11+k%3},ymm1','vpor ymm5,ymm5,ymm1')
I('vmovdqa [r8],ymm5','add r8,32','cmp r8,r9','jne TB_ITER')
# ---------------- strips, literal side
wl('T_SETUP','SM',4,'T_END'); wl('T1_SETUP','SM',1,'T_END')
L('T_ITER')
I('tzcnt rax,rbx','add eax,esi','lea r13,[r14+16]','blsr rbx,rbx','cmovz rbx,[r13]','cmovz rsi,[r13+8]','cmovz r14,r13',
  f'movzx r8d,word ptr [rsp+2*rax+{F["W16"]-2}]',f'mov ecx,[rsp+4*rax+{F["LOG"]-4}]','movzx ecx,word ptr [rdi+2*rcx]','add ecx,r8d','test r8d,r8d','cmovz ecx,r15d','mov r15d,ecx',
  'movzx edx,word ptr [r11+2*rax]','movzx edx,byte ptr [rsp+rdx]',f'movzx edx,byte ptr [rsp+rdx+{F["V"]}]',f'mov eax,[rsp+4*rax+{F["LOG"]}]',
  'mov r8d,[r9]','add r9,4','movzx ecx,cx','add ecx,r10d','add r10d,r8d','mov [rbp],ecx',f'add eax,[rsp+4*rdx+{F["DONE"]}]','mov [rbp+4],eax',
  'mov eax,[rsp+0x28c8]','sub eax,ecx','cmp eax,r8d','jb BAD')
I(f'add dword ptr [rsp+4*rdx+{F["THICK"]}],1',f'add [rsp+4*rdx+{F["TR"]}],r8d','movzx edx,byte ptr [r11+rdx+0x200]','shl r8d,8','or r8d,edx','mov [rbp+8],r8d','add rbp,12','dec r12d','jnz T_ITER')
L('T_END',False); I('nop')
L('TX_PRE'); I('movzx ecx,word ptr [r11+2*rax-2]','movzx ecx,byte ptr [rsp+rcx]',f'movzx ecx,byte ptr [rsp+rcx+{F["V"]}]',f'mov rcx,[rsp+8*rcx+{F["CUR8"]}]')

# ---------------- the next window's first sixteen
L('N_ALL')
for k in range(16): I(f'movzx eax,byte ptr [rsp+{F["LISTS"]+1776+k}]',f'movzx eax,byte ptr [rsp+rax+{F["V"]}]',f'mov [rsp+{F["TMP"]+k}],al')
I(f'vmovdqa xmm0,[rsp+{F["TMP"]}]',f'vmovdqa [rsp+{F["V"]+240}],xmm0',f'mov eax,[rsp+{F["LOG"]+4*223}]',f'mov [rsp+{F["LOG"]-4}],eax',f'movzx eax,word ptr [rsp+{F["W16"]+2*223}]',f'mov [rsp+{F["W16"]-2}],ax')
# ---------------- the plain variant: the shipped list move on byte indices, then the queue, one loop, nothing late
def plain(name,n=8):
    L(name)
    for k in range(n):
        if k: L(f'PL_{k}',False)
        I(f'movzx eax,byte ptr [r8+{2*k+1}]','cmp eax,33',f'jae PSLOW{k}')
        L(f'PLT_{k}',False)
        I('shl eax,6','vpshufb xmm2,xmm0,[r11+rax]','vpshufb xmm3,xmm1,[r11+rax+16]','vpshufb xmm1,xmm1,[r11+rax+32]','vpshufb xmm4,xmm0,[r11+rax+48]','vpor xmm0,xmm2,xmm3','vpor xmm1,xmm1,xmm4')
        L(f'PLQ_{k}',False)
        I('vmovd eax,xmm0','movzx eax,al',f'mov ecx,[rsp+4*rax+{F["CUR"]}]','vmovdqu [rdi+2*rcx],ymm15',f'mov [rdx+{4*k}],ecx',f'mov [r10+{k}],al',f'add cx,[r9+{2*k}]',f'mov [rsp+4*rax+{F["CUR"]}],ecx',f'vpbroadcastw ymm5,[r9+{2*k}]','vpaddw ymm15,ymm15,ymm5')
    L(f'{name}_E',False); I(f'add r8,{2*n}',f'add r9,{2*n}',f'add rdx,{4*n}',f'add r10,{n}','cmp r8,rbx','jne '+name)
plain('PL')
for k in range(8):
    L(f'PSLOW{k}'); I(*(['vmovdqa ymm6,[rbp]','vpalignr ymm7,ymm6,ymm1,15','vpblendvb ymm6,ymm6,ymm7,ymm8','vmovdqa [rbp],ymm6']*4)); I(f'jmp PLQ_{k}')
# ---- the chase's hops among the queue's literals: rbp links, r12 tape, r13d bits, r14d temporary
def qh(name,L_,pre,form):
    L(name)
    lab=lambda k: f'[r8+{16*(k>>1)+1+(k&1)}]'
    h=0
    def hops(k):
        for e in range(2):
            d=4*(2*k+e)
            if pre: I(f'bzhi r14d,[r12+{d+4*pre}],r13d','prefetcht0 [rbp+4*r14]')
            I(f'bzhi r14d,[r12+{d}],r13d','mov r14d,[rbp+4*r14]',f'mov [r12+{d+4*L_}],r14d')
    if form=='byte':
        for k in range(16):
            I(f'movzx eax,byte ptr {lab(k)}',f'movzx eax,byte ptr [rsp+rax+{F["V"]}]')
            I(f'mov ecx,[rsp+4*rax+{F["CUR"]}]','vmovdqu [rdi+2*rcx],ymm15',f'mov [rdx+{4*k}],ecx',f'add cx,[r9+{2*k}]',f'mov [rsp+4*rax+{F["CUR"]}],ecx',f'vpbroadcastw ymm0,[r9+{2*k}]','vpaddw ymm15,ymm15,ymm0')
            hops(k)
        I('sub r8,-128','add r9,32','add rdx,64')
    else:
        for k in range(0,16,2):
            I(f'movzx eax,word ptr [r8+{16*(k>>1)+1}]','movzx esi,ah','movzx eax,al',f'movzx eax,byte ptr [rsp+rax+{F["V"]}]',f'movzx esi,byte ptr [rsp+rsi+{F["V"]}]',
              f'mov rcx,[rsp+8*rax+{F["CUR8"]}]',f'mov r11,[rsp+8*rsi+{F["CUR8"]}]','rorx ebx,ecx,16','shrd ebx,r11d,16',f'mov [rdx+{2*k}],ebx',
              'vmovdqu [rcx],ymm15',f'add cx,[r9+{2*k+F["W2"]-F["W16"]}]',f'mov [rsp+8*rax+{F["CUR8"]}],rcx',f'vpbroadcastw ymm0,[r9+{2*k}]','vpaddw ymm15,ymm15,ymm0')
            hops(k)
            I('vmovdqu [r11],ymm15',f'add r11w,[r9+{2*k+2+F["W2"]-F["W16"]}]',f'mov [rsp+8*rsi+{F["CUR8"]}],r11',f'vpbroadcastw ymm0,[r9+{2*k+2}]','vpaddw ymm15,ymm15,ymm0')
            hops(k+1)
        I('sub r8,-128','add r9,32','add rdx,32')
    I('sub r12,-128','cmp r8,r10','jne '+name)
for n in (12,16,24,32):
    for pre in (0,n//2):
        for form in ('byte','ptr'): qh(f'QH_{n}_{pre}_{form}',n,pre,form)
L('FL_LANE')
I('mov rax,[rsp+0x28d0]')
for k in range(4): I(f'vmovdqa ymm{k+1},[r12+{32*k}]',f'vpsrld ymm{k+1},ymm{k+1},17')
I('vpackusdw ymm1,ymm1,ymm2','vpackusdw ymm3,ymm3,ymm4')
for _ in range(4): I('vpunpcklwd ymm2,ymm1,ymm3','vpunpckhwd ymm4,ymm1,ymm3')
I('vpermq ymm1,ymm2,0xd8','vpermq ymm3,ymm4,0xd8','vmovdqu [rax],ymm1','vmovdqu [rax+32],ymm3','mov ecx,[r12+128]','shr ecx,17','cmp ecx,[rsp+0x28d8]','add rax,64','mov [rsp+0x28d0],rax','test eax,511','mov ecx,[rsp+0x28dc]','add ecx,32','mov [rsp+0x28dc],ecx')
open('a1.s','w').write('\n'.join(o)+'\n')
