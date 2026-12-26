# Instruction lists for the pricing model only; nothing here is ever run.
o=['.intel_syntax noprefix','.text']
def L(n,al=False):
    if al: o.append('.p2align 5')
    o.append(n+':')
def I(s): o.extend('    '+y.strip() for y in s.replace(';','\n').split('\n') if y.strip())
SL=0x540; BY=0xE00; NAME=0x1D00; TAIL=0x1D40
# ---- common pieces
def slotreg(p, store='esi'):
    return
def SHIFT4(): # shipped list move
    I('''movzx r9d,byte ptr [rcx+rdx]
    cmp r9,33
    jae X_NOP''')
def LISTMOVE():
    I('''shl r9d,6
    lea rsi,[rip+X_NOP]
    vpshufb xmm2,xmm4,[r9+rsi-64]
    vpshufb xmm8,xmm11,[r9+rsi-48]
    vpshufb xmm9,xmm4,[r9+rsi-16]
    vpor xmm4,xmm8,xmm2
    vpshufb xmm8,xmm11,[r9+rsi-32]
    vpor xmm11,xmm9,xmm8''')
L('X_NOP'); I('nop')
# ==== S0: the shipped loop by hand (control)
def walker(pre, first, slotted, p_reg):
    # blocks: {pre}L head, {pre}F far, {pre}B after move, {pre}W walk, {pre}Q queue, {pre}C chunk, {pre}T strip, {pre}N next
    L(pre+'L',True)
    if not slotted:
        I(f'movzx r9d,byte ptr [rcx+rdx]; cmp r9,33; jae {pre}F'); L(pre+'M'); LISTMOVE(); I(f'jmp {pre}B')
        L(pre+'B',True); I('vmovd esi,xmm4; movzx r11d,sil')
    else:
        I(f'vpbroadcastb ymm1,[rdx]; vpcmpeqb ymm3,ymm4,ymm1; vpmovmskb r11d,ymm3; tzcnt r11d,r11d; jb {pre}F')
        L(pre+'B'); I('vpandn ymm4,ymm3,ymm4; vpcmpgtb ymm3,ymm1,ymm4; vpsubb ymm4,ymm4,ymm3')
    L(pre+'X'); I(f'test r8,r8; je {pre}E')
    L(pre+'W'); I(f'tzcnt r9,r8; blsr r8,r8; bzhi rsi,r10,r9; shrx r15,rsi,rdx; cmp r15,17; jae {pre}T')
    L(pre+'Q'); I(f'mov r12d,[rsp+r11*8+{SL}]; mov r13d,[rsp+r11*8+{SL+4}]; vmovd xmm2,edi; vpbroadcastw ymm2,xmm2; vpaddw ymm8,ymm2,ymm0; lea esi,[r12+r15]; cmp esi,r13d; ja {pre}C')
    if not slotted:
        L(pre+'S'); I(f'mov rdx,[rsp+40]; vmovdqu [rdx+r12*2],ymm8; mov [rsp+r11*8+{SL}],esi; mov rdx,r9; add di,r15w; jae {pre}L')
        L(pre+'N'); I(f'mov rdx,r9; jmp {pre}L') # after a strip
    else:
        L(pre+'S'); I(f'vmovdqu [rbx+r12*2],ymm8; mov [rsp+r11*8+{SL}],esi; lea rdx,[rcx+r9]; add di,r15w; jae {pre}L')
        L(pre+'N'); I(f'lea rdx,[rcx+r9]; jmp {pre}L')
def epoch(pre):
    L(pre+'P'); 
    for k in range(32): I(f'vmovdqu ymm1,[rsp+{SL}]; vpaddd ymm1,ymm1,[rsp+{SL}]; vmovdqu [rax],ymm1')
    I(f'jmp {pre}L')
def chunk(pre):
    L(pre+'C'); I(f'''mov esi,r13d; sub esi,r12d; je {pre}C1''')
    L(pre+'C0'); I('mov rdx,[rsp+40]; vmovdqu [rdx+r12*2],ymm8')
    L(pre+'C1'); I(f'''mov eax,[rsp+0x20]; cmp eax,[rsp+0x24]; je X_NOP''')
    L(pre+'C2'); I(f'''lea edx,[rax+1]; mov [rsp+0x20],edx; mov rdx,[rsp+0x30]; mov dword ptr [rdx+rax*4],-1
      mov r14d,[rsp+r11*4+0x2100]; cmp r14d,-1; je X_NOP''')
    L(pre+'C3'); I(f'''mov [rdx+r14*4],eax; mov [rsp+r11*4+0x2100],eax; shl eax,10; add r12d,esi; sub r12d,eax; add [rsp+r11*4+0x2500],r12d
      vmovd xmm2,esi; vpbroadcastw ymm2,xmm2; vpaddw ymm8,ymm8,ymm2; mov rdx,[rsp+40]; vmovdqu [rdx+rax*2],ymm8
      mov edx,eax; sub edx,esi; add edx,r15d; mov [rsp+r11*8+{SL}],edx; add eax,1008; mov [rsp+r11*8+{SL+4}],eax; mov rdx,r9; add di,r15w; jae {pre}L''')
def strip(pre, slotted, suf='T', back=None):
    L(pre+suf)
    if slotted: I(f'movzx r11d,byte ptr [rsp+r11+{NAME}]; mov r14d,r11d')
    I(f'''mov rsi,r9; sub rsi,rdx; cmp rsi,22; ja X_NOP''')
    L(pre+suf+'1'); I('''mov rdx,[rsp+0x38]; shl edx,16; movzx esi,di; or esi,edx; mov rdx,[rsp+0x40]; mov [rsp+0x538],rsi
      lea r12d,[rsi+rdx]; lea rdx,[r15+r12]; cmp rdx,[rsp+0x68]; ja X_NOP''')
    L(pre+suf+'2'); I('''mov edx,r15d; movabs rsi,0x204081022000000; mulx rdx,rdx,rsi; imul esi,r15d,0x5FDFBF7F; cmp esi,0x2040811; sbb edx,-1
      add [rsp+0xF8],rdx; inc qword ptr [rsp+0x90]; mov rsi,[rsp+0x48]; mov edx,esi; sub edx,r12d; cmp edx,r15d; jae '''+pre+suf+'3')
    L(pre+suf+'3'); I(f'''mov r10,[rsp+0x30]; cmp r10,[rsp+0x80]; je X_NOP''')
    L(pre+suf+'4'); I(f'''mov [r10],r12d; lea edx,[r11*4]; mov esi,[rsp+r11*8+{SL}]; add esi,[rsp+rdx+0x2500]; mov [r10+4],esi; mov esi,r15d; shl esi,8; or esi,r11d; mov [r10+8],esi
      add r10,12; mov [rsp+0x30],r10; inc dword ptr [rsp+rdx+0x2900]; add [rsp+rdx+0x2D00],r15d; mov r10,[rsp+0x40]; add r10d,r15d; cmp [rsp+0x48],r12d
      mov rdx,[rsp+0x60]; mov [rsp+0x40],r10; cmova edx,r10d; mov [rsp+0x60],rdx; mov r10,[rsp+0xC0]; jmp {back or pre+'N'}''')
def far(pre):
    # shipped's `second`: about 40 instructions over 7 rows; ranks under 64 one row
    L(pre+'F'); I('''lea eax,[r9-33]; movzx esi,byte ptr [rsp+rax+'''+str(TAIL)+''']; vmovd xmm2,eax; vpbroadcastb ymm2,xmm2; vpcmpgtb ymm2,ymm2,[rip+X_NOP]
       vmovdqu ymm5,[rsp+'''+str(TAIL)+''']; vperm2i128 ymm6,ymm5,ymm11,2; vpalignr ymm6,ymm5,ymm6,15; vpblendvb ymm5,ymm5,ymm6,ymm2; vmovdqu [rsp+'''+str(TAIL)+'''],ymm5
       cmp eax,32; jae X_NOP''')
    L(pre+'F1'); I(f'''vpalignr xmm11,xmm11,xmm4,15; vpslldq xmm4,xmm4,1; vmovd xmm2,esi; vpor xmm4,xmm4,xmm2; jmp {pre}B''')
def wordend(pre, slotted):
    L(pre+'E'); I('mov r14,[rsp+0x118]; mov r13,[rsp+0x110]; mov rsi,rdx; and esi,63; add rsi,r14')
    L(pre+'E0'); I(f'cmp r14,[rsp+0x120]; je X_NOP')
    L(pre+'E1'); I(f'add r14,64; add r13,8; mov r8,[r13]; add rcx,64; test r8,r8; je {pre}E0')
    L(pre+'E2'); I(f'''mov [rsp+0x118],r14; mov [rsp+0x110],r13; tzcnt r9,r8; blsr r8,r8; lea rdx,[r14+r9]; sub rdx,rsi; cmp rdx,22; ja X_NOP''')
    L(pre+'E3'); I(f'''inc rsi; mov r10,rsi; shr r10,3; and esi,7; mov r15,[rsp+0x100]; shrx rsi,[r15+r10],rsi; bzhi r15,rsi,rdx; mov r10,[rsp+0x128]; mov r10,[r10+r13]; shr r10,1; cmp r15,17; jae {pre}T'''); L(pre+'E4'); I(f'jmp {pre}Q')
walker('S0','',False,'rdx'); far('S0'); wordend('S0',False); epoch('S0'); chunk('S0'); strip('S0',False)
# ==== A
def farA(pre, back, s='byte ptr [rdx]', cur=SL):
    L(pre+'F'); I(f'''movzx eax,{s}; vpcmpeqb ymm3,ymm4,[rip+X_NOP]; vpmovmskb r11d,ymm3; tzcnt r11d,r11d; movzx esi,byte ptr [rsp+rax+{TAIL-33}]
      movzx r15d,byte ptr [rsp+r11+{NAME}]; mov byte ptr [rsp+r11+{NAME}],sil
      mov r12,[rsp+r11*8+{cur}]; mov [rsp+r15*8+{BY}],r12; mov r12,[rsp+rsi*8+{BY}]; mov [rsp+r11*8+{cur}],r12
      vmovd xmm2,eax; vpbroadcastb ymm2,xmm2; vpcmpgtb ymm2,ymm2,[rip+X_NOP]; vmovd xmm6,r15d
      vmovdqu ymm5,[rsp+{TAIL}]; vperm2i128 ymm7,ymm5,ymm6,3; vpalignr ymm6,ymm5,ymm7,15; vpblendvb ymm5,ymm5,ymm6,ymm2; vmovdqu [rsp+{TAIL}],ymm5
      vmovdqa ymm1,[rip+X_NOP]; cmp eax,65; jae X_NOP''')
    L(pre+'F1'); I(f'jmp {back}')
walker('KA','',True,'rdx'); farA('KA','KAB'); wordend('KA',True); epoch('KA'); chunk('KA'); strip('KA',True)
# ==== W: A's step in windows of K literals, bitmaps shifted to the literal
for K in (8,12):
    P=f'W{K}'
    L(P+'0',True); I(f'''mov rax,r14; shr rax,3; mov ecx,r14d; and ecx,7; mov rdx,[rsp+0x110]; mov r8,[rdx+rax]; mov r10,[rsp+0x128]; mov r10,[r10+rax]; shrx r8,r8,rcx; shrx r10,r10,rcx
      shr r10,1; blsr r8,r8; xor r9d,r9d; add r14,[rsp+0x130]; popcnt rax,r8; cmp eax,{K}; jb {P}Z''')
    for k in range(K):
        a,b=('r9','rcx') if k%2==0 else ('rcx','r9')
        p=f'{P}_{k}'
        L(p+'L'); I(f'vpbroadcastb ymm1,[r14+{a}]; vpcmpeqb ymm3,ymm4,ymm1; vpmovmskb r11d,ymm3; tzcnt r11d,r11d; jb {p}F')
        L(p+'B'); I(f'vpandn ymm4,ymm3,ymm4; vpcmpgtb ymm3,ymm1,ymm4; vpsubb ymm4,ymm4,ymm3; tzcnt {b},r8; blsr r8,r8; bzhi rsi,r10,{b}; shrx r15,rsi,{a}; cmp r15,17; jae {p}T')
        L(p+'Q'); I(f'mov r12d,[rsp+r11*8+{SL}]; mov r13d,[rsp+r11*8+{SL+4}]; vmovd xmm2,edi; vpbroadcastw ymm2,xmm2; vpaddw ymm8,ymm2,ymm0; lea esi,[r12+r15]; cmp esi,r13d; ja {p}C')
        L(p+'S'); I(f'vmovdqu [rbx+r12*2],ymm8; mov [rsp+r11*8+{SL}],esi; add di,r15w; jb X_NOP')
    L(P+'9'); I(f'add r14,r9; sub r14,[rsp+0x130]; cmp r14,[rsp+0x138]; jb {P}0')
    L(P+'Z'); I(f'jmp X_NOP')
    for k in range(K):
        a='r9'
        p=f'{P}_{k}'; nxt = f'{P}_{k+1}L' if k+1<K else P+'9'
        farA(p,p+'B','byte ptr [r14+r9]')
        strip(p,True,back=nxt)
        L(p+'C'); I('mov esi,r13d; sub esi,r12d; je X_NOP'); L(p+'C0'); I('vmovdqu [rbx+r12*2],ymm8')
        L(p+'C1'); I('mov eax,[rsp+0x20]; cmp eax,[rsp+0x24]; je X_NOP')
        L(p+'C3'); I(f'''lea edx,[rax+1]; mov [rsp+0x20],edx; mov rdx,[rsp+0x30]; mov dword ptr [rdx+rax*4],-1; movzx r13d,byte ptr [rsp+r11+{NAME}]; mov edx,[rsp+r13*4+0x2100]; mov [rdx+rax*4],eax; mov [rsp+r13*4+0x2100],eax; shl eax,10; add r12d,esi; sub r12d,eax; add [rsp+r13*4+0x2500],r12d
          vmovd xmm2,esi; vpbroadcastw ymm2,xmm2; vpaddw ymm8,ymm8,ymm2; vmovdqu [rbx+rax*2],ymm8
          mov edx,eax; sub edx,esi; add edx,r15d; mov [rsp+r11*8+{SL}],edx; add eax,1008; mov [rsp+r11*8+{SL+4}],eax; add di,r15w; jae {nxt}''')
# ==== B
# stage arrays: SY symbols (in place), M V U W at frame, dense R8 W8 W32 LOG
F=dict(M=0x4000,V=0x4500,U=0x4A00,W=0x4F00,R8=0x5400,W8=0x5900,W32=0x5E00,LOG=0x6F00,CNT=0x8000,LIST=0x8100,SUM=0x8600,LITW=0x8900,ONEW=0x8A00,STW=0x8B00,OWN=0x9000,BASE=0x9200)
import json; json.dump(F,open('frame.json','w'))
L('BV1',True) # 32 symbols: masks, digits, bitmaps
I(f'''vmovdqu ymm0,[rsi]; vpcmpgtb ymm1,ymm0,ymm15; vmovdqa [r8],ymm1; vpsubb ymm2,ymm0,ymm14; vpandn ymm2,ymm1,ymm2; vmovdqa [r9],ymm2; vpcmpeqb ymm3,ymm0,ymm13
  vpmovmskb eax,ymm1; vpmovmskb edx,ymm3; not edx; mov [r10],eax; mov [r10+256],edx; add rsi,32; add r8,32; add r9,32; add r10,4; cmp rsi,r15; jb BV1''')
L('BV2',True)
I(f'''vmovdqa ymm2,[r9]; vmovdqu ymm4,[r9+1]; vpaddb ymm4,ymm4,ymm4; vpaddb ymm4,ymm4,ymm2; vpcmpgtb ymm5,ymm2,ymm13; vpand ymm4,ymm4,ymm5; vmovdqa [r9+1280],ymm4; add r9,32; cmp r9,r15; jb BV2''')
L('BV3',True)
I(f'''vmovdqu ymm4,[r9+1]; vmovdqu ymm5,[r9+3]; vpsllw ymm5,ymm5,2; vpcmpgtb ymm6,ymm4,ymm12; vpand ymm5,ymm5,ymm6; vpaddb ymm4,ymm4,ymm5
   vpcmpgtb ymm5,ymm4,ymm11; vpand ymm5,ymm5,[r9-1280+5]; vpaddb ymm4,ymm4,ymm5; vpcmpgtb ymm5,ymm10,ymm4; vpsubb ymm4,ymm4,ymm14; vpand ymm4,ymm4,ymm5; vmovdqa [r9+1280],ymm4
   vpandn ymm5,ymm5,[r8]; vpmovmskb eax,ymm5; mov [r10],eax''')
for k in range(4):
    I(f'''mov rax,[rsi+{8*k}]; pext rax,rax,[r8+{8*k}]; mov [rdi],rax; mov rdx,[r9+1280+{8*k}]; pext rdx,rdx,[r8+{8*k}]; mov [rdi+1280],rdx; popcnt rcx,[r8+{8*k}]; shr ecx,3; add rdi,rcx''')
I('add rsi,32; add r8,32; add r9,32; add r10,4; cmp rsi,r15; jb BV3')
L('BV4',True) # widen and coarse sums, 16 literals; rank bias
I('''vmovdqu xmm1,[rdi]; vpmovzxbd ymm2,xmm1; vmovdqa [rdx],ymm2; vpsrldq xmm3,xmm1,8; vpmovzxbd ymm3,xmm3; vmovdqa [rdx+32],ymm3
  vpsadbw xmm1,xmm1,xmm13; vmovdqa [rsi],xmm5; vpunpcklqdq xmm2,xmm13,xmm1; vpaddd xmm2,xmm2,xmm1; vpaddd xmm5,xmm2,xmm5; vpunpckhqdq xmm5,xmm5,xmm5; add rdi,16; add rdx,64; add rsi,16; cmp rdi,r15; jb BV4''')
L('BW',True) # strip words: 4 unconditional
I(f'mov rax,[r10]; mov ecx,r8d')
for k in range(4): I(f'tzcnt rdx,rax; blsr rax,rax; add edx,ecx; mov [rdi+{2*k}],dx')
I(f'popcnt rdx,[r10]; lea rdi,[rdi+2*rdx]; popcnt rdx,[r10+{F["LITW"]-F["STW"]}]; mov [rsi],r9d; add r9d,edx; add rsi,4; add r10,8; test rax,rax; jne BWX')
L('BW2'); I('add r8d,64; cmp r8d,r15d; jb BW')
L('BWX'); I('sub rdi,2; tzcnt rdx,rax; blsr rax,rax; add edx,ecx; mov [rdi],dx; test rax,rax; jne BWX')
L('BWY'); I('jmp BW2')
def appendlit(p,i,far,grow,room=True,rp='rdx',wp='rsi',lp='r14',q='rbx'):
    L(p+'L'); I(f'vpbroadcastb ymm1,[{rp}+{i}]; vpcmpeqb ymm3,ymm4,ymm1; vpmovmskb r11d,ymm3; tzcnt r11d,r11d; jb {far}')
    L(p+'B'); I(f'''vpcmpgtb ymm5,ymm1,ymm4; vpsubb ymm4,ymm4,ymm5; vpandn ymm4,ymm3,ymm4; mov r12d,[rsp+r11*8+{SL}]; vmovdqu [{q}+r12*2],ymm8; add r12d,[{wp}+{4*i}]; vpbroadcastw ymm2,[{wp}+{4*i}]; vpaddw ymm8,ymm8,ymm2
       mov [rsp+r11*8+{SL}],r12d; mov [{lp}+{4*i}],r12d''' + (f'; mov r13d,[rsp+r11*8+{SL+4}]; cmp r12d,r13d; ja {grow}' if room else ''))
def grow(p,back):
    L(p); I(f'''mov eax,[rsp+0x20]; cmp eax,[rsp+0x24]; je X_NOP''')
    L(p+'1'); I(f'''lea edx,[rax+1]; mov [rsp+0x20],edx; mov dword ptr [rsp+rax*4+0x9400],-1; movzx r13d,byte ptr [rsp+r11+{NAME}]; mov edx,[rsp+r13*4+0x2100]; mov [rsp+rdx*4+0x9400],eax; mov [rsp+r13*4+0x2100],eax; mov byte ptr [rsp+rax+{F["OWN"]}],r13b
      shl eax,10; mov ecx,[rsp+r11*8+{SL+4}]; sub r12d,ecx; add ecx,[rsp+r13*4+0x2500]; sub ecx,eax; mov [rsp+r13*4+0x2500],ecx; mov [rsp+rax*4+{F["BASE"]}],ecx
      vmovd xmm2,r12d; vpbroadcastw ymm2,xmm2; vpsubw ymm3,ymm8,ymm2; vmovdqu [rbx+rax*2],ymm3; add r12d,eax; mov [rsp+r11*8+{SL}],r12d; add eax,1008; mov [rsp+r11*8+{SL+4}],eax; jmp {back}''')
for v,room in (('BA',True),('BC',False)):
    L(v+'0',True)
    for i in range(8): appendlit(f'{v}_{i}',i,f'{v}_{i}F',f'{v}_{i}G',room)
    L(v+'9'); I(f'add rdx,8; add rsi,32; add r14,32; cmp rdx,rdi; jb {v}0')
    for i in range(8):
        farA(f'{v}_{i}',f'{v}_{i}B',f'byte ptr [rdx+{i}]')
        if room: grow(f'{v}_{i}G', f'{v}_{i+1}L' if i<7 else v+'9')
# room test for a group of 64 (candidate C)
L('CR',True); I(f'''vpsadbw ymm1,ymm13,[rdx+1280]; vpsadbw ymm2,ymm13,[rdx+1312]; vpaddd ymm1,ymm1,ymm2; vextracti128 xmm2,ymm1,1; vpaddd xmm1,xmm1,xmm2; vpunpckhqdq xmm2,xmm1,xmm1; vpaddd xmm1,xmm1,xmm2; vpbroadcastd ymm1,xmm1''')
for k in range(4): I(f'vmovdqa ymm{5+k%2},[rsp+{SL+256+32*k}]; vpsubd ymm{5+k%2},ymm{5+k%2},[rsp+{SL+32*k}]; vpcmpgtd ymm{5+k%2},ymm1,ymm{5+k%2}' + ('; vpor ymm7,ymm7,ymm%d'%(5+k%2)))
I('vpmovmskb eax,ymm7; test eax,eax; jne CRG'); L('CRG'); 
for k in range(3): I(f'tzcnt eax,eax; mov ecx,[rsp+0x20]; lea edx,[rcx+1]; mov [rsp+0x20],edx; mov r12d,[rsp+{SL}]; mov [rsp+{SL}],ecx; mov [rsp+{SL+256}],ecx; mov [rsp+0x9400],ecx; mov [rsp+0x9200],ecx; mov [rsp+0x2100],ecx; mov [rsp+0x2500],r12d; add ecx,1008; sub r12d,ecx; shl ecx,2; blsr eax,eax')
I('jmp BC0')
# strip pass, one strip
L('BS',True); I(f'''movzx eax,word ptr [r13]; add r13,2; lea ecx,[rax+1]; mov edx,ecx; shr edx,3; mov r8,[rsp+rdx+{F["LITW"]}]; mov r9,[rsp+rdx+{F["ONEW"]}]; and ecx,7; shrx r8,r8,rcx; shrx r9,r9,rcx; tzcnt r8,r8; bts r9,r8; inc r8d; bzhi r9,r9,r8
  mov edx,eax; shr edx,6; mov ecx,[rsp+rdx*4+{F["CNT"]}]; mov r8,[rsp+rdx*8+{F["LITW"]}]; bzhi r8,r8,rax; popcnt r8,r8; add ecx,r8d
  mov edx,ecx; shr edx,3; mov r10,[rsp+rdx*8+{F["W8"]}]; mov r11d,[rsp+rdx*8+{F["SUM"]}]; and ecx,7; shl ecx,3; bzhi r10,r10,rcx; imul r10,rbp; shr r10,56; add r11,r10
  add r11,[rsp+0x48]; mov r12d,[rsp+rcx*4+{F["LOG"]}]; mov edx,r12d; shr edx,10; movzx r8d,byte ptr [rsp+rdx+{F["OWN"]}]; add r12d,[rsp+rdx*4+{F["BASE"]}]
  mov [r14],r11d; mov [r14+4],r12d; mov r10d,r9d; shl r10d,8; or r10d,r8d; mov [r14+8],r10d; add r14,12; inc dword ptr [rsp+r8*4+0x2900]; add [rsp+r8*4+0x2D00],r9d; add [rsp+0x48],r9
  mulx rdx,r9,r9; imul esi,r9d,0x5FDFBF7F; cmp esi,0x2040811; sbb edx,-1; add [rsp+0xF8],rdx
  cmp r11,[rsp+0x50]; ja X_NOP''')
L('BS2'); I('cmp r13,rdi; jb BS')
L('BB',True) # a batch's own work: setups, tests, tail padding, carrying leftovers
I('\n'.join(['mov rax,[rsp+0x100]; lea rcx,[rax+64]; add rdx,rcx; cmp rdx,[rsp+0x108]; mov [rsp+0x108],rdx']*10))
L('BBX'); I('mov rax,[rsp+0x60]; mov [rsp+0x60],rax')
# ==== H: scheduled lookups. rbp buf, r8 live, rcx in, r9 out index, r10/r15 table handles, rax e, rdi c, k30 in rbx
def hu(p,j,slow,out='[r9]',sched='[r14+2*r9]',t0='rsi',last=False,k30='rbx',k56='r11'):
    ta,tb=('r10','r15') if j%2==0 else ('r15','r10')
    L(p+'L'); I(f'shrx rax,rbp,{ta}; mov eax,[{ta}+4*rax+10]')
    if last: I(f'mov rdi,[rcx]; bswap rdi; shrx rdi,rdi,r8; or rbp,rdi; andn rdx,r8,{k56}; shr edx,3; add rcx,rdx; or r8,56')
    I(f'shlx rbp,rbp,rax; movzx {ta}d,word ptr {sched}; add {ta},{t0}; sub r8d,eax; shrx edi,eax,{k30[1:].join(['e','']) if 0 else 'e'+k30[1:]}; test edi,edi; je {slow}')
    L(p+'B'); I(f'shr eax,6; mov {out},eax; add r9,rdi')
def hslow(p,back):
    L(p); I('''mov [rsp+0x200],r9; mov [rsp+0x208],rcx; mov [rsp+0x210],r8; mov edx,eax; shr edx,16; and edx,15; movzx eax,ax; mov edi,54; sub edi,edx; shrx rdi,rbp,rdi; bzhi edi,edi,edx; add edi,eax; movzx eax,word ptr [rsi+2*rdi]
      cmp eax,0xffff; je X_NOP'''); L(p+'1'); I(f'''mov edx,eax; and edx,31; shr eax,6; shlx rbp,rbp,rdx; sub r8d,edx; mov rdi,[rcx]; bswap rdi; shrx rdi,rdi,r8; or rbp,rdi; mov edx,63; sub edx,r8d; shr edx,3; add rcx,rdx; or r8d,56; cmp eax,[rsp+0x220]; je X_NOP'''); L(p+'2'); I(f'''mov byte ptr [r9],al; inc r9; mov rdi,[rsp+0x208]; jmp {back}''')
L('H0',True)
for j in range(4): hu(f'H_{j}',j,f'H_{j}S',last=j==3)
L('H9'); I('cmp r9,r12; jb H0')
for j in range(4): hslow(f'H_{j}S', f'H_{j+1}L' if j<3 else 'H9')
L('HS',True) # schedule, one group
I('''movzx eax,byte ptr [rsi]; inc rsi; vmovdqa ymm1,[rdi+rax*8]; vmovdqu [rdx-2],ymm1; vmovdqu [rdx+30],ymm1; vmovdqu [rdx+62],ymm1; vmovdqu [rdx+66],ymm1; vmovdqa xmm2,[rcx+rax*8]; cmp al,[rsi]; mov r9,r10; cmove r9,r11; vmovdqa xmm2,[rcx+r9]; vmovdqu [rdx+88],xmm2; add rdx,100; cmp rdx,r8; jb HS''')
L('HC'); I('\n'.join(['mov rax,[rsp+0x100]; mov [rsp+0x108],rdx; add rax,rdx; cmp rax,[rsp+0x110]']*8))
# ==== J: H's lookups and B's append in one loop: 4 lookups, then G literals.  Registers: all of H's but T0 and k56 (memory), append: rdx->spill?
# buf rbp live r8 in rcx out r9 ta r10 tb r15 e rax c rdi k30 rbx | r-pointer r14, w32/log pointer rsi, q base r13, slot r11, cur r12, scratch rdx
for V,G in [(v,g) for v in ('J','K','S') for g in (3,5,8)]:
    P=f'{V}{G}'; room=V!='K'
    L(P+'0',True)
    for j in range(4):
        hu(f'{P}h{j}',j,f'{P}h{j}S',out='[rsp+r9+0xA000]',sched='[rsp+2*r9+0xB000]',t0='[rsp+0x230]',last=j==3,k56='[rsp+0x238]')
    for i in range(G):
        L(f'{P}a{i}L'); I(f'vpbroadcastb ymm1,[r14+{i}]; vpcmpeqb ymm3,ymm4,ymm1; vpmovmskb r11d,ymm3; tzcnt r11d,r11d; jb {P}a{i}F')
        L(f'{P}a{i}B'); I(f'''vpcmpgtb ymm5,ymm1,ymm4; vpsubb ymm4,ymm4,ymm5; vpandn ymm4,ymm3,ymm4; mov r12d,[rsp+r11*8+{SL}]; vmovdqu [r13+r12*2],ymm8; add r12d,[rsi+{4*i}]; vpbroadcastw ymm2,[rsi+{4*i}]; vpaddw ymm8,ymm8,ymm2
          mov [rsp+r11*8+{SL}],r12d; mov [rsi+{4*i+4352}],r12d''' + (f'; cmp r12d,[rsp+r11*8+{SL+4}]; ja {P}a{i}G' if room else ''))
    L(P+'9'); I(('mov rax,[rsp+0x260]; mov [rsp+0x260],rax; '*4 if V=='S' else '')+f'add r14,{G}; add rsi,{4*G}; cmp r9,[rsp+0x240]; jae X_NOP'); L(P+'8'); I(f'cmp r14,[rsp+0x248]; jb {P}0')
    L(P+'X'); I('mov rax,[rsp+0x250]; mov [rsp+0x250],rax; jmp X_NOP')
    for j in range(4): hslow(f'{P}h{j}S', f'{P}h{j+1}L' if j<3 else P+'a0L')
    for i in range(G):
        farA(f'{P}a{i}',f'{P}a{i}B',f'byte ptr [r14+{i}]'); grow(f'{P}a{i}G', f'{P}a{i+1}L' if i+1<G else P+'9')

# ==== I: H lookups and A's step in windows of ten literals, masks made from the bytes at each window; cursors are pointers
def iwin(P,K,sp):
    L(P+'0'); 
    if sp: I('mov [rsp+0x260],rcx; mov [rsp+0x268],r8; mov [rsp+0x270],r9; mov [rsp+0x278],rbx')
    I("""vmovdqu ymm1,[r14]; vmovdqu ymm2,[r14+32]; vpcmpgtb ymm3,ymm1,ymm15; vpcmpgtb ymm5,ymm2,ymm15; vpmovmskb esi,ymm3; vpmovmskb r12d,ymm5; shl r12,32; or rsi,r12
       vpcmpeqb ymm1,ymm1,ymm13; vpcmpeqb ymm2,ymm2,ymm13; vpmovmskb r13d,ymm1; vpmovmskb r12d,ymm2; shl r12,32; or r13,r12; not r13; shr r13,1; blsr rsi,rsi; xor r11d,r11d; popcnt rax,rsi; cmp eax,%d; jb X_NOP"""%K)
    for k in range(K):
        a,b=('r11','rdx') if k%2==0 else ('rdx','r11'); p=f'{P}_{k}'
        L(p+'L'); I(f'vpbroadcastb ymm1,[r14+{a}]; vpcmpeqb ymm3,ymm4,ymm1; vpmovmskb eax,ymm3; tzcnt eax,eax; jb {p}F')
        L(p+'B'); I(f'vpandn ymm4,ymm3,ymm4; vpcmpgtb ymm3,ymm1,ymm4; vpsubb ymm4,ymm4,ymm3; tzcnt {b},rsi; blsr rsi,rsi; bzhi rdi,r13,{b}; shrx rdi,rdi,{a}; cmp rdi,17; jae {p}T')
        L(p+'Q'); I(f'mov r12,[rsp+rax*8+{SL}]; vmovdqu [r12],ymm8; lea r12,[r12+2*rdi]; cmp r12,[rsp+rax*8+{SL+0x100}]; ja {p}C')
        L(p+'S'); I(f'mov [rsp+rax*8+{SL}],r12; vmovd xmm2,edi; vpbroadcastw ymm2,xmm2; vpaddw ymm8,ymm8,ymm2')
    L(P+'9'); I('add r14,r11; vmovd eax,xmm8; movzx eax,ax; cmp eax,65300; ja X_NOP'); 
    L(P+'8'); 
    if sp: I('mov rcx,[rsp+0x260]; mov r8,[rsp+0x268]; mov r9,[rsp+0x270]; mov rbx,[rsp+0x278]')
    I('mov rax,r9; sub rax,r14; cmp rax,[rsp+0x240]')
    I(f'jae {P}J'); L(P+'J')
    for k in range(K):
        p=f'{P}_{k}'; nxt=f'{P}_{k+1}L' if k+1<K else P+'9'
        farA(p,p+'B','byte ptr [r14+r11]')
        strip(p,True,back=nxt)
        L(p+'C'); I('mov eax,[rsp+0x20]; cmp eax,[rsp+0x24]; je X_NOP')
        L(p+'C3'); I(f"""lea edx,[rax+1]; mov [rsp+0x20],edx; mov rdx,[rsp+0x30]; mov dword ptr [rdx+rax*4],-1; movzx r13d,byte ptr [rsp+r11+{NAME}]; mov edx,[rsp+r13*4+0x2100]; mov [rdx+rax*4],eax; mov [rsp+r13*4+0x2100],eax; shl eax,10; add r12d,esi; sub r12d,eax; add [rsp+r13*4+0x2500],r12d
          vmovd xmm2,esi; vpbroadcastw ymm2,xmm2; vpaddw ymm8,ymm8,ymm2; vmovdqu [rbx+rax*2],ymm8
          mov edx,eax; sub edx,esi; add edx,r15d; mov [rsp+r11*8+{SL}],rdx; add eax,1008; mov [rsp+r11*8+{SL+0x100}],rax; jmp {nxt}""")
for V,sp in (('I',False),('Z',True)):
  for nb in (1,2,3):
    P=f'{V}{nb}'
    for q in range(nb):
        L(f'{P}h{q}',q==0)
        for j in range(4): hu(f'{P}h{q}{j}',j,f'{P}h{q}{j}S',out='[r9]',sched='[rsp+2*r9+0xB000]',t0='[rsp+0x230]',last=j==3,k56='[rsp+0x238]')
        L(f'{P}h{q}Y')
        if nb==1: I('nop')
        else: I('nop')
    iwin(P,10 if nb>1 else 5,sp)
    for q in range(nb):
        for j in range(4): hslow(f'{P}h{q}{j}S', f'{P}h{q}{j+1}L' if j<3 else f'{P}h{q}Y')
L('END'); I('nop')
open('k.s','w').write('\n'.join(o)+'\n')
