
target/release/examples/ab:     file format elf64-x86-64


Disassembly of section .text:

0000000000182050 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front>:
182050:	mov    r11,QWORD PTR [rdi+0x130]
182057:	cmp    r11,0xdbba1
18205e:	setae  al
182061:	cmp    rdx,0x1000000
182068:	setae  r10b
18206c:	or     r10b,al
18206f:	jne    182242 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x1f2>
182075:	mov    r10,rdx
182078:	shr    r10,0x6
18207c:	lea    rax,[r10+0x3]
182080:	cmp    QWORD PTR [r8+0x10],rax
182084:	jne    182242 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x1f2>
18208a:	cmp    QWORD PTR [r8+0x28],rax
18208e:	jne    182242 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x1f2>
182094:	push   rbp
182095:	mov    rbp,rsp
182098:	push   r15
18209a:	push   r14
18209c:	push   r13
18209e:	push   r12
1820a0:	push   rbx
1820a1:	and    rsp,0xffffffffffffffc0
1820a5:	sub    rsp,0xfc0
1820ac:	mov    QWORD PTR [rsp],0x0
1820b4:	sub    rsp,0xec0
1820bb:	mov    QWORD PTR [rsp+0x110],rcx
1820c3:	vmovups xmm0,XMMWORD PTR [rdi+0x30]
1820c8:	vmovaps XMMWORD PTR [rsp+0x120],xmm0
1820d1:	vmovdqu xmm4,XMMWORD PTR [rdi+0x40]
1820d6:	vmovups ymm0,YMMWORD PTR [rdi+0x110]
1820de:	vmovaps YMMWORD PTR [rsp+0xe00],ymm0
1820e7:	vmovups ymm0,YMMWORD PTR [rdi+0xf0]
1820ef:	vmovaps YMMWORD PTR [rsp+0xde0],ymm0
1820f8:	vmovups ymm0,YMMWORD PTR [rdi+0xd0]
182100:	vmovaps YMMWORD PTR [rsp+0xdc0],ymm0
182109:	vmovdqu ymm0,YMMWORD PTR [rdi+0x50]
18210e:	vmovdqu ymm1,YMMWORD PTR [rdi+0x70]
182113:	vmovdqu ymm2,YMMWORD PTR [rdi+0x90]
18211b:	vmovdqu ymm3,YMMWORD PTR [rdi+0xb0]
182123:	vmovdqa YMMWORD PTR [rsp+0xda0],ymm3
18212c:	vmovdqa YMMWORD PTR [rsp+0xd80],ymm2
182135:	vmovdqa YMMWORD PTR [rsp+0xd60],ymm1
18213e:	vmovdqa YMMWORD PTR [rsp+0xd40],ymm0
182147:	mov    r15,QWORD PTR [r9+0x10]
18214b:	lea    r14,[r11+0x80010]
182152:	sub    r14,r15
182155:	mov    QWORD PTR [rsp+0x58],r8
18215a:	mov    QWORD PTR [rsp+0x118],rdx
182162:	mov    QWORD PTR [rsp+0x108],r10
18216a:	jbe    1821f2 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x1a2>
182170:	mov    rax,QWORD PTR [r9]
182173:	sub    rax,r15
182176:	cmp    r14,rax
182179:	ja     1857e1 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x3791>
18217f:	mov    rbx,QWORD PTR [r9+0x8]
182183:	lea    rax,[rbx+r15*1]
182187:	cmp    r14,0x2
18218b:	jb     1821e8 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x198>
18218d:	lea    rdx,[r14-0x1]
182191:	mov    QWORD PTR [rsp+0x38],rdi
182196:	mov    rdi,rax
182199:	mov    QWORD PTR [rsp+0xf0],rsi
1821a1:	xor    esi,esi
1821a3:	mov    r12,r9
1821a6:	mov    r13,r11
1821a9:	vmovdqa YMMWORD PTR [rsp+0xc0],ymm4
1821b2:	vzeroupper
1821b5:	call   QWORD PTR [rip+0xe15fd]        # 2637b8 <memset@GLIBC_2.2.5>
1821bb:	vmovdqa ymm4,YMMWORD PTR [rsp+0xc0]
1821c4:	mov    r11,r13
1821c7:	mov    r9,r12
1821ca:	mov    rdi,QWORD PTR [rsp+0x38]
1821cf:	mov    rsi,QWORD PTR [rsp+0xf0]
1821d7:	mov    r8,QWORD PTR [rsp+0x58]
1821dc:	add    r15,r14
1821df:	dec    r15
1821e2:	add    rbx,r15
1821e5:	mov    rax,rbx
1821e8:	mov    BYTE PTR [rax],0x0
1821eb:	inc    r15
1821ee:	mov    QWORD PTR [r9+0x10],r15
1821f2:	mov    eax,0xf0f0f0f1
1821f7:	imul   rax,r11
1821fb:	shr    rax,0x24
1821ff:	mov    QWORD PTR [r8+0x40],0x0
182207:	lea    edx,[rax+rax*2]
18220a:	add    edx,0xc
18220d:	cmp    QWORD PTR [r8+0x30],rdx
182211:	jb     185787 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x3737>
182217:	mov    rax,r15
18221a:	shr    rax,0x2b
18221e:	and    r15,0xfffffffffffff800
182225:	shl    r15,0x15
182229:	test   rax,rax
18222c:	mov    r13d,0x201
182232:	cmove  r13,r15
182236:	test   r13b,r13b
182239:	je     182245 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x1f5>
18223b:	xor    eax,eax
18223d:	jmp    18559d <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x354d>
182242:	xor    eax,eax
182244:	ret
182245:	mov    QWORD PTR [rsp+0x48],rdx
18224a:	mov    rax,QWORD PTR [r8+0x38]
18224e:	mov    QWORD PTR [rsp+0xb0],rax
182256:	shr    r13,0x20
18225a:	mov    DWORD PTR [r8+0x90],0x0
182265:	mov    r12,QWORD PTR [r8+0x58]
182269:	mov    r15,r13
18226c:	sub    r15,r12
18226f:	mov    QWORD PTR [rsp+0x88],r13
182277:	mov    QWORD PTR [rsp+0x38],rdi
18227c:	mov    QWORD PTR [rsp+0xf0],rsi
182284:	mov    QWORD PTR [rsp+0x68],r11
182289:	vmovdqa YMMWORD PTR [rsp+0xc0],ymm4
182292:	jbe    182308 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x2b8>
182294:	mov    rax,QWORD PTR [r8+0x48]
182298:	sub    rax,r12
18229b:	mov    rbx,r12
18229e:	cmp    r15,rax
1822a1:	ja     185847 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x37f7>
1822a7:	mov    r14,QWORD PTR [r8+0x50]
1822ab:	lea    rax,[r14+rbx*4]
1822af:	cmp    r15,0x2
1822b3:	jb     1822fb <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x2ab>
1822b5:	mov    rdx,r12
1822b8:	not    rdx
1822bb:	add    rdx,r13
1822be:	shl    rdx,0x2
1822c2:	mov    rdi,rax
1822c5:	mov    esi,0xff
1822ca:	mov    r13,r9
1822cd:	vzeroupper
1822d0:	call   QWORD PTR [rip+0xe14e2]        # 2637b8 <memset@GLIBC_2.2.5>
1822d6:	mov    r9,r13
1822d9:	mov    r13,QWORD PTR [rsp+0x88]
1822e1:	mov    r8,QWORD PTR [rsp+0x58]
1822e6:	lea    rax,[rbx+r13*1]
1822ea:	sub    rax,r12
1822ed:	lea    rax,[r14+rax*4]
1822f1:	add    rax,0xfffffffffffffffc
1822f5:	add    rbx,r15
1822f8:	dec    rbx
1822fb:	mov    DWORD PTR [rax],0xffffffff
182301:	inc    rbx
182304:	mov    QWORD PTR [r8+0x58],rbx
182308:	mov    r15,QWORD PTR [r8+0x88]
18230f:	cmp    r15,0xe
182313:	jae    1823b4 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x364>
182319:	mov    edx,0xe
18231e:	sub    rdx,r15
182321:	mov    rax,QWORD PTR [r8+0x78]
182325:	sub    rax,r15
182328:	mov    r12,r15
18232b:	cmp    rdx,rax
18232e:	ja     185892 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x3842>
182334:	mov    QWORD PTR [rsp+0x28],r9
182339:	mov    r14,QWORD PTR [r8+0x80]
182340:	mov    rbx,r12
182343:	shl    rbx,0xa
182347:	lea    rax,[r14+rbx*1]
18234b:	cmp    r15,0xd
18234f:	mov    QWORD PTR [rsp+0xa8],r14
182357:	je     182392 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x342>
182359:	mov    r13,r15
18235c:	shl    r13,0xa
182360:	mov    edx,0x3400
182365:	sub    rdx,r13
182368:	mov    rdi,rax
18236b:	xor    esi,esi
18236d:	vzeroupper
182370:	call   QWORD PTR [rip+0xe1442]        # 2637b8 <memset@GLIBC_2.2.5>
182376:	sub    rbx,r13
182379:	mov    r13,QWORD PTR [rsp+0x88]
182381:	lea    rax,[rbx+r14*1]
182385:	add    rax,0x3400
18238b:	sub    r12,r15
18238e:	add    r12,0xd
182392:	mov    edx,0x400
182397:	mov    rdi,rax
18239a:	xor    esi,esi
18239c:	vzeroupper
18239f:	call   QWORD PTR [rip+0xe1413]        # 2637b8 <memset@GLIBC_2.2.5>
1823a5:	inc    r12
1823a8:	mov    r8,QWORD PTR [rsp+0x58]
1823ad:	mov    r9,QWORD PTR [rsp+0x28]
1823b2:	jmp    1823c9 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x379>
1823b4:	mov    rax,QWORD PTR [r8+0x80]
1823bb:	mov    QWORD PTR [rsp+0xa8],rax
1823c3:	mov    r12d,0xe
1823c9:	mov    QWORD PTR [r8+0x88],r12
1823d0:	mov    rax,QWORD PTR [r8+0x50]
1823d4:	mov    QWORD PTR [rsp+0x98],rax
1823dc:	mov    rax,QWORD PTR [r9+0x8]
1823e0:	mov    QWORD PTR [rsp+0x28],rax
1823e5:	lea    rdi,[rsp+0x540]
1823ed:	xor    ebx,ebx
1823ef:	mov    r15,QWORD PTR [rip+0xe13c2]        # 2637b8 <memset@GLIBC_2.2.5>
1823f6:	mov    edx,0x800
1823fb:	xor    esi,esi
1823fd:	vzeroupper
182400:	call   r15
182403:	lea    rdi,[rsp+0x138]
18240b:	mov    edx,0x400
182410:	xor    esi,esi
182412:	call   r15
182415:	lea    rdi,[rsp+0x1648]
18241d:	mov    edx,0x400
182422:	mov    esi,0xff
182427:	call   r15
18242a:	lea    rdi,[rsp+0xe48]
182432:	mov    edx,0x400
182437:	mov    esi,0xff
18243c:	call   r15
18243f:	lea    rdi,[rsp+0x1a48]
182447:	mov    edx,0x400
18244c:	xor    esi,esi
18244e:	call   r15
182451:	lea    rdi,[rsp+0x1248]
182459:	mov    edx,0x400
18245e:	xor    esi,esi
182460:	call   r15
182463:	mov    rdi,QWORD PTR [rsp+0x58]
182468:	mov    rdx,QWORD PTR [rdi+0x8]
18246c:	mov    rax,QWORD PTR [rdx]
18246f:	test   rax,rax
182472:	je     18249a <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x44a>
182474:	mov    r12,QWORD PTR [rsp+0x38]
182479:	mov    r11,QWORD PTR [rsp+0x68]
18247e:	vmovdqa ymm11,YMMWORD PTR [rsp+0xc0]
182487:	vmovdqa xmm4,XMMWORD PTR [rsp+0x120]
182490:	mov    r10,QWORD PTR [rsp+0xb0]
182498:	jmp    1824f2 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x4a2>
18249a:	xor    r8d,r8d
18249d:	xor    ebx,ebx
18249f:	mov    r14,QWORD PTR [rsp+0x118]
1824a7:	mov    r12,QWORD PTR [rsp+0x38]
1824ac:	mov    r11,QWORD PTR [rsp+0x68]
1824b1:	mov    rcx,QWORD PTR [rsp+0x108]
1824b9:	vmovdqa ymm11,YMMWORD PTR [rsp+0xc0]
1824c2:	vmovdqa xmm4,XMMWORD PTR [rsp+0x120]
1824cb:	mov    r10,QWORD PTR [rsp+0xb0]
1824d3:	data16 data16 data16 cs nop WORD PTR [rax+rax*1+0x0]
1824e0:	cmp    rcx,rbx
1824e3:	je     182515 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x4c5>
1824e5:	mov    rax,QWORD PTR [rdx+rbx*8+0x8]
1824ea:	inc    rbx
1824ed:	test   rax,rax
1824f0:	je     1824e0 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x490>
1824f2:	tzcnt  r9,rax
1824f7:	blsr   r8,rax
1824fc:	mov    rcx,rbx
1824ff:	shl    rcx,0x6
182503:	or     rcx,r9
182506:	xor    eax,eax
182508:	cmp    rcx,0x15
18250c:	jbe    182523 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x4d3>
18250e:	xor    eax,eax
182510:	jmp    185595 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x3545>
182515:	mov    al,0x1
182517:	mov    rbx,rcx
18251a:	mov    rcx,r14
18251d:	cmp    rcx,0x15
182521:	ja     18250e <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x4be>
182523:	mov    QWORD PTR [rsp+0x60],0x0
18252c:	mov    QWORD PTR [rsp+0x120],rdx
182534:	mov    rdx,QWORD PTR [rsp+0x48]
182539:	lea    rdx,[r10+rdx*4]
18253d:	mov    QWORD PTR [rsp+0x80],rdx
182545:	mov    r14d,DWORD PTR [r12+0x13c]
18254d:	mov    rdx,QWORD PTR [rdi+0x20]
182551:	inc    rcx
182554:	mov    QWORD PTR [rsp+0x100],rdx
18255c:	bzhi   rdx,QWORD PTR [rdx],rcx
182561:	mov    r12d,0xffffffff
182567:	dec    rdx
18256a:	mov    QWORD PTR [rsp+0x48],r14
18256f:	je     1825f9 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x5a9>
182575:	vmovd  ecx,xmm4
182579:	movzx  ecx,cl
18257c:	cmp    rdx,0x11
182580:	jae    182619 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x5c9>
182586:	mov    rsi,rdx
182589:	mov    edi,DWORD PTR [rsp+rcx*8+0x540]
182590:	mov    edx,DWORD PTR [rsp+rcx*8+0x544]
182597:	mov    QWORD PTR [rsp+0x78],rsi
18259c:	add    esi,edi
18259e:	cmp    esi,edx
1825a0:	jbe    18269c <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x64c>
1825a6:	mov    esi,edx
1825a8:	sub    esi,edi
1825aa:	je     1825bf <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x56f>
1825ac:	vmovdqa ymm0,YMMWORD PTR [rip+0xffffffffffe8ac6c]        # d220 <__abi_tag+0xcf24>
1825b4:	mov    r14,QWORD PTR [rsp+0x28]
1825b9:	vmovdqu YMMWORD PTR [r14+rdi*2],ymm0
1825bf:	test   r13d,r13d
1825c2:	je     18536d <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x331d>
1825c8:	mov    r14,QWORD PTR [rsp+0x98]
1825d0:	mov    DWORD PTR [r14],0xffffffff
1825d7:	cmp    DWORD PTR [rsp+rcx*4+0xe48],0xffffffff
1825df:	je     1852bd <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x326d>
1825e5:	mov    edi,DWORD PTR [rsp+rcx*4+0x1648]
1825ec:	mov    DWORD PTR [r14+rdi*4],0x0
1825f4:	jmp    1852c8 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x3278>
1825f9:	mov    QWORD PTR [rsp+0x78],rdx
1825fe:	mov    QWORD PTR [rsp+0x90],0x0
18260a:	xor    r15d,r15d
18260d:	xor    edx,edx
18260f:	xor    edi,edi
182611:	xor    r14d,r14d
182614:	jmp    185336 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x32e6>
182619:	cmp    rdx,r11
18261c:	ja     18536d <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x331d>
182622:	movabs rsi,0x204081022000000
18262c:	mulx   r15,r15,rsi
182631:	imul   esi,edx,0xefdfbf7f
182637:	cmp    esi,0x2040811
18263d:	sbb    r15d,0xffffffff
182641:	cmp    r14d,edx
182644:	mov    QWORD PTR [rsp+0x78],rdx
182649:	jae    1826c2 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x672>
18264b:	test   r14d,r14d
18264e:	je     1855af <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x355f>
182654:	mov    DWORD PTR [r10],0x0
18265b:	lea    esi,[rcx*4+0x0]
182662:	mov    r11d,DWORD PTR [rsp+rcx*8+0x540]
18266a:	mov    edi,DWORD PTR [rsp+rsi*1+0x138]
182671:	add    edi,r11d
182674:	mov    DWORD PTR [r10+0x4],edi
182678:	mov    edi,r14d
18267b:	shl    edi,0x8
18267e:	or     edi,ecx
182680:	mov    DWORD PTR [r10+0x8],edi
182684:	inc    DWORD PTR [rsp+rsi*1+0x1a48]
18268b:	add    r10,0xc
18268f:	add    DWORD PTR [rsp+rsi*1+0x1248],r14d
182697:	jmp    1855b7 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x3567>
18269c:	vmovdqa ymm0,YMMWORD PTR [rip+0xffffffffffe8ab7c]        # d220 <__abi_tag+0xcf24>
1826a4:	mov    rdx,QWORD PTR [rsp+0x28]
1826a9:	vmovdqu YMMWORD PTR [rdx+rdi*2],ymm0
1826ae:	mov    DWORD PTR [rsp+rcx*8+0x540],esi
1826b5:	xor    r14d,r14d
1826b8:	mov    rdi,QWORD PTR [rsp+0x78]
1826bd:	jmp    18531c <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x32cc>
1826c2:	mov    DWORD PTR [r10],0x0
1826c9:	lea    esi,[rcx*4+0x0]
1826d0:	mov    edi,DWORD PTR [rsp+rcx*8+0x540]
1826d7:	add    edi,DWORD PTR [rsp+rsi*1+0x138]
1826de:	mov    DWORD PTR [r10+0x4],edi
1826e2:	mov    edi,edx
1826e4:	shl    edi,0x8
1826e7:	or     edi,ecx
1826e9:	mov    DWORD PTR [r10+0x8],edi
1826ed:	lea    rcx,[r10+0xc]
1826f1:	mov    QWORD PTR [rsp+0x30],rcx
1826f6:	inc    DWORD PTR [rsp+rsi*1+0x1a48]
1826fd:	add    DWORD PTR [rsp+rsi*1+0x1248],edx
182704:	xor    edi,edi
182706:	mov    ecx,0x1
18270b:	mov    QWORD PTR [rsp+0x90],rcx
182713:	mov    ecx,edx
182715:	mov    QWORD PTR [rsp+0x60],rcx
18271a:	xor    r14d,r14d
18271d:	mov    ecx,r15d
182720:	mov    QWORD PTR [rsp+0xf8],rcx
182728:	test   al,al
18272a:	jne    18534e <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x32fe>
182730:	mov    QWORD PTR [rsp+0x40],rdx
182735:	mov    rax,QWORD PTR [rsp+0x100]
18273d:	mov    r10,QWORD PTR [rax+rbx*8]
182741:	shr    r10,1
182744:	mov    rcx,rbx
182747:	shl    rcx,0x6
18274b:	add    rcx,QWORD PTR [rsp+0xf0]
182753:	mov    rax,QWORD PTR [rsp+0x48]
182758:	lea    edx,[rax+0x1]
18275b:	mov    DWORD PTR [rsp+0x74],edx
18275f:	not    eax
182761:	mov    DWORD PTR [rsp+0xbc],eax
182768:	xor    eax,eax
18276a:	vmovdqa ymm0,YMMWORD PTR [rip+0xffffffffffe8aaae]        # d220 <__abi_tag+0xcf24>
182772:	vmovdqa ymm1,YMMWORD PTR [rip+0xffffffffffe8abc6]        # d340 <__abi_tag+0xd044>
18277a:	vmovdqa ymm5,YMMWORD PTR [rip+0xffffffffffe8ab5e]        # d2e0 <__abi_tag+0xcfe4>
182782:	vmovdqa ymm6,YMMWORD PTR [rip+0xffffffffffe8a996]        # d120 <__abi_tag+0xce24>
18278a:	vmovdqa ymm7,YMMWORD PTR [rip+0xffffffffffe8ab0e]        # d2a0 <__abi_tag+0xcfa4>
182792:	mov    DWORD PTR [rsp+0x50],r12d
182797:	mov    QWORD PTR [rsp+0x38],0x0
1827a0:	mov    rdx,r9
1827a3:	mov    QWORD PTR [rsp+0xc0],r10
1827ab:	movzx  r9d,BYTE PTR [rcx+rdx*1]
1827b0:	cmp    r9,0x21
1827b4:	jb     1827eb <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x79b>
1827b6:	jmp    182820 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x7d0>
1827b8:	nop    DWORD PTR [rax+rax*1+0x0]
1827c0:	mov    rdx,QWORD PTR [rsp+0x28]
1827c5:	vmovdqu YMMWORD PTR [rdx+r12*2],ymm8
1827cb:	mov    DWORD PTR [rsp+r11*8+0x540],esi
1827d3:	mov    rdx,r9
1827d6:	add    di,r15w
1827da:	jb     182af9 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0xaa9>
1827e0:	movzx  r9d,BYTE PTR [rcx+rdx*1]
1827e5:	cmp    r9,0x21
1827e9:	jae    182820 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x7d0>
1827eb:	shl    r9d,0x6
1827ef:	lea    rsi,[rip+0xffffffffffe98e4a]        # 1b640 <_RNvNtCsfRra0z5hKeI_5mibz24runs5STEPS>
1827f6:	vpshufb xmm2,xmm4,XMMWORD PTR [r9+rsi*1-0x40]
1827fd:	vpshufb xmm8,xmm11,XMMWORD PTR [r9+rsi*1-0x30]
182804:	vpshufb xmm9,xmm4,XMMWORD PTR [r9+rsi*1-0x10]
18280b:	vpor   xmm4,xmm8,xmm2
18280f:	vpshufb xmm8,xmm11,XMMWORD PTR [r9+rsi*1-0x20]
182816:	vpor   xmm11,xmm9,xmm8
18281b:	jmp    1829d8 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x988>
182820:	mov    r11d,r9d
182823:	movzx  esi,BYTE PTR [rsp+r9*1+0xd1f]
18282c:	add    r9,0xffffffffffffffdf
182830:	vinserti128 ymm8,ymm11,xmm11,0x1
182836:	cmp    r11b,0x40
18283a:	ja     18286d <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x81d>
18283c:	vmovdqa ymm9,YMMWORD PTR [rsp+0xd40]
182845:	inc    r9b
182848:	vmovd  xmm10,r9d
18284d:	vpbroadcastb ymm10,xmm10
182852:	vpcmpgtb ymm10,ymm10,ymm1
182856:	vperm2i128 ymm8,ymm8,ymm9,0x21
18285c:	vpalignr ymm8,ymm9,ymm8,0xf
182862:	vpblendvb ymm8,ymm9,ymm8,ymm10
182868:	jmp    1829bc <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x96c>
18286d:	vmovd  xmm9,r9d
182872:	vpbroadcastb ymm9,xmm9
182877:	vmovdqa ymm3,ymm11
18287b:	vmovdqa ymm11,YMMWORD PTR [rsp+0xd40]
182884:	vmovdqa ymm12,YMMWORD PTR [rsp+0xd60]
18288d:	vmovdqa ymm13,YMMWORD PTR [rsp+0xd80]
182896:	vmovdqa ymm14,YMMWORD PTR [rsp+0xda0]
18289f:	vmovdqa ymm10,YMMWORD PTR [rsp+0xdc0]
1828a8:	vpmaxub ymm15,ymm9,ymm1
1828ac:	vpcmpeqb ymm15,ymm9,ymm15
1828b1:	vperm2i128 ymm8,ymm8,ymm11,0x21
1828b7:	vpalignr ymm8,ymm11,ymm8,0xf
1828bd:	vpblendvb ymm8,ymm11,ymm8,ymm15
1828c3:	vpminub ymm15,ymm9,YMMWORD PTR [rip+0xffffffffffe8a8f5]        # d1c0 <__abi_tag+0xcec4>
1828cb:	vpcmpeqb ymm15,ymm9,ymm15
1828d0:	vperm2i128 ymm11,ymm11,ymm12,0x21
1828d6:	vpalignr ymm11,ymm12,ymm11,0xf
1828dc:	vpblendvb ymm11,ymm11,ymm12,ymm15
1828e2:	vpminub ymm15,ymm9,YMMWORD PTR [rip+0xffffffffffe8a996]        # d280 <__abi_tag+0xcf84>
1828ea:	vpcmpeqb ymm15,ymm9,ymm15
1828ef:	vperm2i128 ymm12,ymm12,ymm13,0x21
1828f5:	vpalignr ymm12,ymm13,ymm12,0xf
1828fb:	vpblendvb ymm12,ymm12,ymm13,ymm15
182901:	vpminub ymm15,ymm9,YMMWORD PTR [rip+0xffffffffffe8a8d7]        # d1e0 <__abi_tag+0xcee4>
182909:	vpcmpeqb ymm15,ymm9,ymm15
18290e:	vperm2i128 ymm13,ymm13,ymm14,0x21
182914:	vpalignr ymm13,ymm14,ymm13,0xf
18291a:	vpblendvb ymm13,ymm13,ymm14,ymm15
182920:	vpminub ymm15,ymm9,ymm5
182924:	vpcmpeqb ymm15,ymm9,ymm15
182929:	vperm2i128 ymm14,ymm14,ymm10,0x21
18292f:	vpalignr ymm14,ymm10,ymm14,0xf
182935:	vpblendvb ymm14,ymm14,ymm10,ymm15
18293b:	vmovdqa ymm15,YMMWORD PTR [rsp+0xde0]
182944:	vpminub ymm2,ymm9,ymm6
182948:	vpcmpeqb ymm2,ymm9,ymm2
18294c:	vperm2i128 ymm10,ymm10,ymm15,0x21
182952:	vpalignr ymm10,ymm15,ymm10,0xf
182958:	vpblendvb ymm2,ymm10,ymm15,ymm2
18295e:	vpminub ymm10,ymm9,ymm7
182962:	vpcmpeqb ymm9,ymm9,ymm10
182967:	vmovdqa ymm10,YMMWORD PTR [rsp+0xe00]
182970:	vperm2i128 ymm15,ymm15,ymm10,0x21
182976:	vpalignr ymm15,ymm10,ymm15,0xf
18297c:	vpblendvb ymm9,ymm15,ymm10,ymm9
182982:	vmovdqa YMMWORD PTR [rsp+0xd60],ymm11
18298b:	vmovdqa ymm11,ymm3
18298f:	vmovdqa YMMWORD PTR [rsp+0xd80],ymm12
182998:	vmovdqa YMMWORD PTR [rsp+0xda0],ymm13
1829a1:	vmovdqa YMMWORD PTR [rsp+0xdc0],ymm14
1829aa:	vmovdqa YMMWORD PTR [rsp+0xde0],ymm2
1829b3:	vmovdqa YMMWORD PTR [rsp+0xe00],ymm9
1829bc:	vmovdqa YMMWORD PTR [rsp+0xd40],ymm8
1829c5:	vpalignr xmm11,xmm11,xmm4,0xf
1829cb:	vpslldq xmm2,xmm4,0x1
1829d0:	vmovd  xmm8,esi
1829d4:	vpor   xmm4,xmm8,xmm2
1829d8:	vmovd  esi,xmm4
1829dc:	movzx  r11d,sil
1829e0:	test   r8,r8
1829e3:	je     18330c <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x12bc>
1829e9:	tzcnt  r9,r8
1829ee:	blsr   r8,r8
1829f3:	bzhi   rsi,r10,r9
1829f8:	shrx   r15,rsi,rdx
1829fd:	cmp    r15,0x11
182a01:	jae    18335b <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x130b>
182a07:	mov    r12d,DWORD PTR [rsp+r11*8+0x540]
182a0f:	mov    edx,DWORD PTR [rsp+r11*8+0x544]
182a17:	vmovd  xmm2,edi
182a1b:	vpbroadcastw ymm2,xmm2
182a20:	vpaddw ymm8,ymm2,ymm0
182a24:	lea    esi,[r12+r15*1]
182a28:	cmp    esi,edx
182a2a:	jbe    1827c0 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x770>
182a30:	mov    esi,edx
182a32:	sub    esi,r12d
182a35:	je     182a4a <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x9fa>
182a37:	mov    r10,QWORD PTR [rsp+0x28]
182a3c:	vmovdqu YMMWORD PTR [r10+r12*2],ymm8
182a42:	mov    r10,QWORD PTR [rsp+0xc0]
182a4a:	cmp    r14d,r13d
182a4d:	je     18536f <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x331f>
182a53:	mov    r12d,r14d
182a56:	mov    r13,QWORD PTR [rsp+0x98]
182a5e:	mov    DWORD PTR [r13+r12*4+0x0],0xffffffff
182a67:	cmp    DWORD PTR [rsp+r11*4+0xe48],0xffffffff
182a70:	je     182a81 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0xa31>
182a72:	mov    r12d,DWORD PTR [rsp+r11*4+0x1648]
182a7a:	mov    DWORD PTR [r13+r12*4+0x0],r14d
182a7f:	jmp    182a89 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0xa39>
182a81:	mov    DWORD PTR [rsp+r11*4+0xe48],r14d
182a89:	lea    r12d,[r14+0x1]
182a8d:	lea    r13d,[r11*4+0x0]
182a95:	mov    DWORD PTR [rsp+r13*1+0x1648],r14d
182a9d:	shl    r14d,0xa
182aa1:	sub    edx,r14d
182aa4:	add    DWORD PTR [rsp+r13*1+0x138],edx
182aac:	vmovd  xmm2,esi
182ab0:	vpbroadcastw ymm2,xmm2
182ab5:	vpaddw ymm2,ymm8,ymm2
182ab9:	mov    rdx,QWORD PTR [rsp+0x28]
182abe:	vmovdqu YMMWORD PTR [rdx+r14*2],ymm2
182ac4:	lea    edx,[r14+r15*1]
182ac8:	sub    edx,esi
182aca:	or     r14d,0x3f0
182ad1:	mov    DWORD PTR [rsp+r11*8+0x540],edx
182ad9:	mov    DWORD PTR [rsp+r11*8+0x544],r14d
182ae1:	mov    r14d,r12d
182ae4:	mov    r13,QWORD PTR [rsp+0x88]
182aec:	mov    rdx,r9
182aef:	add    di,r15w
182af3:	jae    1827e0 <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x790>
182af9:	mov    r10,QWORD PTR [rsp+0x38]
182afe:	cmp    r10,0xe
182b02:	je     18536f <_RNvNtNtCsfRra0z5hKeI_5mibz24runs5ranks5front+0x331f>
182b08:	mov    rdx,r10
182b0b:	shl    rdx,0xa
182b0f:	mov    r12,QWORD PTR [rsp+0xa8]
182b17:	lea    rsi,[r12+rdx*1]
182b1b:	vmovups ymm2,YMMWORD PTR [rsp+0x540]
182b24:	vmovups ymm8,YMMWORD PTR [rsp+0x580]
182b2d:	vmovups ymm9,YMMWORD PTR [rsp+0x5c0]
182b36:	vmovups ymm10,YMMWORD PTR [rsp+0x600]
182b3f:	vshufps ymm2,ymm2,YMMWORD PTR [rsp+0x560],0x88
182b49:	vshufps ymm8,ymm8,YMMWORD PTR [rsp+0x5a0],0x88
182b53:	vpermpd ymm2,ymm2,0xd8
182b59:	vpermpd ymm8,ymm8,0xd8
182b5f:	vshufps ymm9,ymm9,YMMWORD PTR [rsp+0x5e0],0x88
182b69:	vpermpd ymm9,ymm9,0xd8
182b6f:	vshufps ymm10,ymm10,YMMWORD PTR [rsp+0x620],0x88
182b79:	vpermpd ymm10,ymm10,0xd8
182b7f:	vpaddd ymm2,ymm2,YMMWORD PTR [rsp+0x138]
182b88:	vpaddd ymm8,ymm8,YMMWORD PTR [rsp+0x158]
182b91:	vpaddd ymm9,ymm9,YMMWORD PTR [rsp+0x178]
182b9a:	vpaddd ymm10,ymm10,YMMWORD PTR [rsp+0x198]
182ba3:	vmovdqu YMMWORD PTR [r12+rdx*1],ymm2
182ba9:	vmovdqu YMMWORD PTR [r12+rdx*1+0x20],ymm8
182bb0:	vmovdqu YMMWORD PTR [r12+rdx*1+0x40],ymm9
182bb7:	vmovdqu YMMWORD PTR [r12+rdx*1+0x60],ymm10
182bbe:	vmovups ymm2,YMMWORD PTR [rsp+0x640]
182bc7:	vmovups ymm8,YMMWORD PTR [rsp+0x680]
182bd0:	vmovups ymm9,YMMWORD PTR [rsp+0x6c0]
182bd9:	vmovups ymm10,YMMWORD PTR [rsp+0x700]
182be2:	vshufps ymm2,ymm2,YMMWORD PTR [rsp+0x660],0x88
182bec:	vshufps ymm8,ymm8,YMMWORD PTR [rsp+0x6a0],0x88
182bf6:	vpermpd ymm2,ymm2,0xd8
182bfc:	vpermpd ymm8,ymm8,0xd8
182c02:	vshufps ymm9,ymm9,YMMWORD PTR [rsp+0x6e0],0x88
182c0c:	vpermpd ymm9,ymm9,0xd8
182c12:	vshufps ymm10,ymm10,YMMWORD PTR [rsp+0x720],0x88
182c1c:	vpermpd ymm10,ymm10,0xd8
182c22:	vpaddd ymm2,ymm2,YMMWORD PTR [rsp+0x1b8]
182c2b:	vpaddd ymm8,ymm8,YMMWORD PTR [rsp+0x1d8]
182c34:	vpaddd ymm9,ymm9,YMMWORD PTR [rsp+0x1f8]
182c3d:	vpaddd ymm10,ymm10,YMMWORD PTR [rsp+0x218]
182c46:	vmovdqu YMMWORD PTR [r12+rdx*1+0x80],ymm2
182c50:	vmovdqu YMMWORD PTR [r12+rdx*1+0xa0],ymm8
182c5a:	vmovdqu YMMWORD PTR [r12+rdx*1+0xc0],ymm9
182c64:	vmovdqu YMMWORD PTR [r12+rdx*1+0xe0],ymm10
182c6e:	vmovups ymm2,YMMWORD PTR [rsp+0x740]
182c77:	vmovups ymm8,YMMWORD PTR [rsp+0x780]
182c80:	vmovups ymm9,YMMWORD PTR [rsp+0x7c0]
182c89:	vmovups ymm10,YMMWORD PTR [rsp+0x800]
182c92:	vshufps ymm2,ymm2,YMMWORD PTR [rsp+0x760],0x88
182c9c:	vshufps ymm8,ymm8,YMMWORD PTR [rsp+0x7a0],0x88
182ca6:	vpermpd ymm2,ymm2,0xd8
182cac:	vpermpd ymm8,ymm8,0xd8
182cb2:	vshufps ymm9,ymm9,YMMWORD PTR [rsp+0x7e0],0x88
182cbc:	vpermpd ymm9,ymm9,0xd8
182cc2:	vshufps ymm10,ymm10,YMMWORD PTR [rsp+0x820],0x88
182ccc:	vpermpd ymm10,ymm10,0xd8
182cd2:	vpaddd ymm2,ymm2,YMMWORD PTR [rsp+0x238]
182cdb:	vpaddd ymm8,ymm8,YMMWORD PTR [rsp+0x258]
182ce4:	vpaddd ymm9,ymm9,YMMWORD PTR [rsp+0x278]
182ced:	vpaddd ymm10,ymm10,YMMWORD PTR [rsp+0x298]
182cf6:	vmovdqu YMMWORD PTR [r12+rdx*1+0x100],ymm2
182d00:	vmovdqu YMMWORD PTR [r12+rdx*1+0x120],ymm8
182d0a:	vmovdqu YMMWORD PTR [r12+rdx*1+0x140],ymm9
182d14:	vmovdqu YMMWORD PTR [r12+rdx*1+0x160],ymm10
182d1e:	vmovups ymm2,YMMWORD PTR [rsp+0x840]
182d27:	vmovups ymm8,YMMWORD PTR [rsp+0x880]
182d30:	vmovups ymm9,YMMWORD PTR [rsp+0x8c0]
182d39:	vmovups ymm10,YMMWORD PTR [rsp+0x900]
182d42:	vshufps ymm2,ymm2,YMMWORD PTR [rsp+0x860],0x88
182d4c:	vshufps ymm8,ymm8,YMMWORD PTR [rsp+0x8a0],0x88
182d56:	vpermpd ymm2,ymm2,0xd8
182d5c:	vpermpd ymm8,ymm8,0xd8
182d62:	vshufps ymm9,ymm9,YMMWORD PTR [rsp+0x8e0],0x88
182d6c:	vpermpd ymm9,ymm9,0xd8
182d72:	vshufps ymm10,ymm10,YMMWORD PTR [rsp+0x920],0x88
182d7c:	vpermpd ymm10,ymm10,0xd8
182d82:	vpaddd ymm2,ymm2,YMMWORD PTR [rsp+0x2b8]
182d8b:	vpaddd ymm8,ymm8,YMMWORD PTR [rsp+0x2d8]
182d94:	vpaddd ymm9,ymm9,YMMWORD PTR [rsp+0x2f8]
182d9d:	vpaddd ymm10,ymm10,YMMWORD PTR [rsp+0x318]
182da6:	vmovdqu YMMWORD PTR [r12+rdx*1+0x180],ymm2
182db0:	vmovdqu YMMWORD PTR [r12+rdx*1+0x1a0],ymm8
182dba:	vmovdqu YMMWORD PTR [r12+rdx*1+0x1c0],ymm9
182dc4:	vmovdqu YMMWORD PTR [r12+rdx*1+0x1e0],ymm10
182dce:	vmovups ymm2,YMMWORD PTR [rsp+0x940]
182dd7:	vmovups ymm8,YMMWORD PTR [rsp+0x980]
182de0:	vmovups ymm9,YMMWORD PTR [rsp+0x9c0]
182de9:	vmovups ymm10,YMMWORD PTR [rsp+0xa00]
182df2:	vshufps ymm2,ymm2,YMMWORD PTR [rsp+0x960],0x88
182dfc:	vshufps ymm8,ymm8,YMMWORD PTR [rsp+0x9a0],0x88
182e06:	vpermpd ymm2,ymm2,0xd8
182e0c:	vpermpd ymm8,ymm8,0xd8
182e12:	vshufps ymm9,ymm9,YMMWORD PTR [rsp+0x9e0],0x88
182e1c:	vpermpd ymm9,ymm9,0xd8
182e22:	vshufps ymm10,ymm10,YMMWORD PTR [rsp+0xa20],0x88
182e2c:	vpermpd ymm10,ymm10,0xd8
182e32:	vpaddd ymm2,ymm2,YMMWORD PTR [rsp+0x338]
182e3b:	vpaddd ymm8,ymm8,YMMWORD PTR [rsp+0x358]
182e44:	vpaddd ymm9,ymm9,YMMWORD PTR [rsp+0x378]
182e4d:	vpaddd ymm10,ymm10,YMMWORD PTR [rsp+0x398]
182e56:	vmovdqu YMMWORD PTR [r12+rdx*1+0x200],ymm2
182e60:	vmovdqu YMMWORD PTR [r12+rdx*1+0x220],ymm8
182e6a:	vmovdqu YMMWORD PTR [r12+rdx*1+0x240],ymm9
182e74:	vmovdqu YMMWORD PTR [r12+rdx*1+0x260],ymm10
182e7e:	vmovups ymm2,YMMWORD PTR [rsp+0xa40]
182e87:	vmovups ymm8,YMMWORD PTR [rsp+0xa80]
182e90:	vmovups ymm9,YMMWORD PTR [rsp+0xac0]
182e99:	vmovups ymm10,YMMWORD PTR [rsp+0xb00]
182ea2:	vshufps ymm2,ymm2,YMMWORD PTR [rsp+0xa60],0x88
182eac:	vshufps ymm8,ymm8,YMMWORD PTR [rsp+0xaa0],0x88
182eb6:	vpermpd ymm2,ymm2,0xd8
182ebc:	vpermpd ymm8,ymm8,0xd8
182ec2:	vshufps ymm9,ymm9,YMMWORD PTR [rsp+0xae0],0x88
182ecc:	vpermpd ymm9,ymm9,0xd8
182ed2:	vshufps ymm10,ymm10,YMMWORD PTR [rsp+0xb20],0x88
182edc:	vpermpd ymm10,ymm10,0xd8
182ee2:	vpaddd ymm2,ymm2,YMMWORD PTR [rsp+0x3b8]
182eeb:	vpaddd ymm8,ymm8,YMMWORD PTR [rsp+0x3d8]
182ef4:	vpaddd ymm9,ymm9,YMMWORD PTR [rsp+0x3f8]
182efd:	vpaddd ymm10,ymm10,YMMWORD PTR [rsp+0x418]
182f06:	vmovdqu YMMWORD PTR [r12+rdx*1+0x280],ymm2
182f10:	vmovdqu YMMWORD PTR [r12+rdx*1+0x2a0],ymm8
182f1a:	vmovdqu YMMWORD PTR [r12+rdx*1+0x2c0],ymm9
182f24:	vmovdqu YMMWORD PTR [r12+rdx*1+0x2e0],ymm10
182f2e:	vmovups ymm2,YMMWORD PTR [rsp+0xb40]
182f37:	vmovups ymm8,YMMWORD PTR [rsp+0xb80]
182f40:	vmovups ymm9,YMMWORD PTR [rsp+0xbc0]
182f49:	vmovups ymm10,YMMWORD PTR [rsp+0xc00]
182f52:	vshufps ymm2,ymm2,YMMWORD PTR [rsp+0xb60],0x88
182f5c:	vshufps ymm8,ymm8,YMMWORD PTR [rsp+0xba0],0x88
182f66:	vpermpd ymm2,ymm2,0xd8
182f6c:	vpermpd ymm8,ymm8,0xd8
182f72:	vshufps ymm9,ymm9,YMMWORD PTR [rsp+0xbe0],0x88
182f7c:	vpermpd ymm9,ymm9,0xd8
182f82:	vshufps ymm10,ymm10,YMMWORD PTR [rsp+0xc20],0x88
182f8c:	vpermpd ymm10,ymm10,0xd8
182f92:	vpaddd ymm2,ymm2,YMMWORD PTR [rsp+0x438]
182f9b:	vpaddd ymm8,ymm8,YMMWORD PTR [rsp+0x458]
182fa4:	vpaddd ymm9,ymm9,YMMWORD PTR [rsp+0x478]
182fad:	vpaddd ymm10,ymm10,YMMWORD PTR [rsp+0x498]
182fb6:	vmovdqu YMMWORD PTR [r12+rdx*1+0x300],ymm2
182fc0:	vmovdqu YMMWORD PTR [r12+rdx*1+0x320],ymm8
182fca:	vmovdqu YMMWORD PTR [r12+rdx*1+0x340],ymm9
182fd4:	vmovdqu YMMWORD PTR [r12+rdx*1+0x360],ymm10
182fde:	mov    r15d,DWORD PTR [rsp+0xc40]
182fe6:	add    r15d,DWORD PTR [rsp+0x4b8]
182fee:	mov    DWORD PTR [r12+rdx*1+0x380],r15d
182ff6:	mov    r15d,DWORD PTR [rsp+0xc48]
182ffe:	add    r15d,DWORD PTR [rsp+0x4bc]
183006:	mov    DWORD PTR [r12+rdx*1+0x384],r15d
18300e:	mov    r15d,DWORD PTR [rsp+0xc50]
183016:	add    r15d,DWORD PTR [rsp+0x4c0]
18301e:	mov    DWORD PTR [r12+rdx*1+0x388],r15d
183026:	mov    r15d,DWORD PTR [rsp+0xc58]
18302e:	add    r15d,DWORD PTR [rsp+0x4c4]
183036:	mov    DWORD PTR [r12+rdx*1+0x38c],r15d
18303e:	mov    r15d,DWORD PTR [rsp+0xc60]
183046:	add    r15d,DWORD PTR [rsp+0x4c8]
18304e:	mov    DWORD PTR [r12+rdx*1+0x390],r15d
183056:	mov    r15d,DWORD PTR [rsp+0xc68]
18305e:	add    r15d,DWORD PTR [rsp+0x4cc]
183066:	mov    DWORD PTR [r12+rdx*1+0x394],r15d
18306e:	mov    r15d,DWORD PTR [rsp+0xc70]
183076:	add    r15d,DWORD PTR [rsp+0x4d0]
18307e:	mov    DWORD PTR [r12+rdx*1+0x398],r15d
183086:	mov    r15d,DWORD PTR [rsp+0xc78]
18308e:	add    r15d,DWORD PTR [rsp+0x4d4]
183096:	mov    DWORD PTR [r12+rdx*1+0x39c],r15d
18309e:	mov    r15d,DWORD PTR [rsp+0xc80]
1830a6:	add    r15d,DWORD PTR [rsp+0x4d8]
1830ae:	mov    DWORD PTR [r12+rdx*1+0x3a0],r15d
1830b6:	mov    r15d,DWORD PTR [rsp+0xc88]
1830be:	add    r15d,DWORD PTR [rsp+0x4dc]
1830c6:	mov    DWORD PTR [r12+rdx*1+0x3a4],r15d
1830ce:	mov    r15d,DWORD PTR [rsp+0xc90]
1830d6:	add    r15d,DWORD PTR [rsp+0x4e0]
1830de:	mov    DWORD PTR [r12+rdx*1+0x3a8],r15d
1830e6:	mov    r15d,DWORD PTR [rsp+0xc98]
1830ee:	add    r15d,DWORD PTR [rsp+0x4e4]
1830f6:	mov    DWORD PTR [r12+rdx*1+0x3ac],r15d
1830fe:	mov    r15d,DWORD PTR [rsp+0xca0]
183106:	add    r15d,DWORD PTR [rsp+0x4e8]
18310e:	mov    DWORD PTR [r12+rdx*1+0x3b0],r15d
183116:	mov    r15d,DWORD PTR [rsp+0xca8]
18311e:	add    r15d,DWORD PTR [rsp+0x4ec]
183126:	mov    DWORD PTR [r12+rdx*1+0x3b4],r15d
18312e:	mov    r15d,DWORD PTR [rsp+0xcb0]
183136:	add    r15d,DWORD PTR [rsp+0x4f0]
18313e:	mov    DWORD PTR [r12+rdx*1+0x3b8],r15d
183146:	mov    r15d,DWORD PTR [rsp+0xcb8]
18314e:	add    r15d,DWORD PTR [rsp+0x4f4]
183156:	mov    DWORD PTR [r12+rdx*1+0x3bc],r15d
18315e:	mov    r15d,DWORD PTR [rsp+0xcc0]
183166:	add    r15d,DWORD PTR [rsp+0x4f8]
18316e:	mov    DWORD PTR [r12+rdx*1+0x3c0],r15d
183176:	mov    r15d,DWORD PTR [rsp+0xcc8]
18317e:	add    r15d,DWORD PTR [rsp+0x4fc]
183186:	mov    DWORD PTR [r12+rdx*1+0x3c4],r15d
18318e:	mov    r15d,DWORD PTR [rsp+0xcd0]
183196:	add    r15d,DWORD PTR [rsp+0x500]
18319e:	mov    DWORD PTR [r12+rdx*1+0x3c8],r15d
1831a6:	mov    r15d,DWORD PTR [rsp+0xcd8]
1831ae:	add    r15d,DWORD PTR [rsp+0x504]
1831b6:	mov    DWORD PTR [r12+rdx*1+0x3cc],r15d
1831be:	mov    r15d,DWORD PTR [rsp+0xce0]
1831c6:	add    r15d,DWORD PTR [rsp+0x508]
1831ce:	mov    DWORD PTR [r12+rdx*1+0x3d0],r15d
1831d6:	mov    r15d,DWORD PTR [rsp+0xce8]
1831de:	add    r15d,DWORD PTR [rsp+0x50c]
1831e6:	mov    DWORD PTR [r12+rdx*1+0x3d4],r15d
1831ee:	mov    r15d,DWORD PTR [rsp+0xcf0]
1831f6:	add    r15d,DWORD PTR [rsp+0x510]
1831fe:	rex.RB
1831ff:	.byte 0x89
