
/workspace/scratch/fh3s-direct:     file format elf64-x86-64


Disassembly of section .text:

00000000000aa0e0 <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses>:
   aa0e0:	55                   	push   rbp
   aa0e1:	41 57                	push   r15
   aa0e3:	41 56                	push   r14
   aa0e5:	41 55                	push   r13
   aa0e7:	41 54                	push   r12
   aa0e9:	53                   	push   rbx
   aa0ea:	48 83 ec 38          	sub    rsp,0x38
   aa0ee:	49 89 cf             	mov    r15,rcx
   aa0f1:	49 89 d4             	mov    r12,rdx
   aa0f4:	48 8b 47 10          	mov    rax,QWORD PTR [rdi+0x10]
   aa0f8:	48 89 44 24 18       	mov    QWORD PTR [rsp+0x18],rax
   aa0fd:	48 3d 10 80 00 00    	cmp    rax,0x8010
   aa103:	0f 92 c0             	setb   al
   aa106:	44 89 e1             	mov    ecx,r12d
   aa109:	08 c1                	or     cl,al
   aa10b:	f6 c1 01             	test   cl,0x1
   aa10e:	0f 85 69 02 00 00    	jne    aa37d <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x29d>
   aa114:	4d 89 c3             	mov    r11,r8
   aa117:	49 89 f5             	mov    r13,rsi
   aa11a:	48 8b 47 08          	mov    rax,QWORD PTR [rdi+0x8]
   aa11e:	48 89 44 24 20       	mov    QWORD PTR [rsp+0x20],rax
   aa123:	49 81 f8 10 20 00 00 	cmp    r8,0x2010
   aa12a:	0f 92 c0             	setb   al
   aa12d:	49 83 fc 02          	cmp    r12,0x2
   aa131:	0f 92 c1             	setb   cl
   aa134:	08 c1                	or     cl,al
   aa136:	4c 89 44 24 10       	mov    QWORD PTR [rsp+0x10],r8
   aa13b:	48 89 3c 24          	mov    QWORD PTR [rsp],rdi
   aa13f:	0f 84 4c 02 00 00    	je     aa391 <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x2b1>
   aa145:	31 ed                	xor    ebp,ebp
   aa147:	b8 01 00 00 00       	mov    eax,0x1
   aa14c:	49 83 e4 fe          	and    r12,0xfffffffffffffffe
   aa150:	0f 84 29 02 00 00    	je     aa37f <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x29f>
   aa156:	48 8b 0c 24          	mov    rcx,QWORD PTR [rsp]
   aa15a:	48 8b 81 e0 00 00 00 	mov    rax,QWORD PTR [rcx+0xe0]
   aa161:	48 89 44 24 30       	mov    QWORD PTR [rsp+0x30],rax
   aa166:	48 8b 81 e8 00 00 00 	mov    rax,QWORD PTR [rcx+0xe8]
   aa16d:	48 89 44 24 08       	mov    QWORD PTR [rsp+0x8],rax
   aa172:	4c 8b 71 20          	mov    r14,QWORD PTR [rcx+0x20]
   aa176:	48 8b 41 28          	mov    rax,QWORD PTR [rcx+0x28]
   aa17a:	48 89 04 24          	mov    QWORD PTR [rsp],rax
   aa17e:	eb 1c                	jmp    aa19c <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0xbc>
   aa180:	ff 15 82 2d 07 00    	call   QWORD PTR [rip+0x72d82]        # 11cf08 <memcpy@GLIBC_2.14>
   aa186:	4c 8b 5c 24 10       	mov    r11,QWORD PTR [rsp+0x10]
   aa18b:	49 83 c5 02          	add    r13,0x2
   aa18f:	48 89 dd             	mov    rbp,rbx
   aa192:	49 83 c4 fe          	add    r12,0xfffffffffffffffe
   aa196:	0f 84 30 03 00 00    	je     aa4cc <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x3ec>
   aa19c:	41 0f b7 7d 00       	movzx  edi,WORD PTR [r13+0x0]
   aa1a1:	48 89 fa             	mov    rdx,rdi
   aa1a4:	48 83 e2 0f          	and    rdx,0xf
   aa1a8:	74 26                	je     aa1d0 <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0xf0>
   aa1aa:	01 ff                	add    edi,edi
   aa1ac:	48 8d 34 17          	lea    rsi,[rdi+rdx*1]
   aa1b0:	48 3b 74 24 18       	cmp    rsi,QWORD PTR [rsp+0x18]
   aa1b5:	0f 87 2d 03 00 00    	ja     aa4e8 <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x408>
   aa1bb:	48 03 7c 24 20       	add    rdi,QWORD PTR [rsp+0x20]
   aa1c0:	48 89 fe             	mov    rsi,rdi
   aa1c3:	48 89 d3             	mov    rbx,rdx
   aa1c6:	48 01 eb             	add    rbx,rbp
   aa1c9:	73 47                	jae    aa212 <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x132>
   aa1cb:	e9 f2 02 00 00       	jmp    aa4c2 <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x3e2>
   aa1d0:	c1 ef 04             	shr    edi,0x4
   aa1d3:	48 3b 3c 24          	cmp    rdi,QWORD PTR [rsp]
   aa1d7:	0f 83 30 03 00 00    	jae    aa50d <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x42d>
   aa1dd:	41 8b 34 fe          	mov    esi,DWORD PTR [r14+rdi*8]
   aa1e1:	41 8b 54 fe 04       	mov    edx,DWORD PTR [r14+rdi*8+0x4]
   aa1e6:	48 39 54 24 08       	cmp    QWORD PTR [rsp+0x8],rdx
   aa1eb:	0f 92 c0             	setb   al
   aa1ee:	39 f2                	cmp    edx,esi
   aa1f0:	0f 82 66 01 00 00    	jb     aa35c <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x27c>
   aa1f6:	84 c0                	test   al,al
   aa1f8:	0f 85 68 01 00 00    	jne    aa366 <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x286>
   aa1fe:	48 29 f2             	sub    rdx,rsi
   aa201:	48 03 74 24 30       	add    rsi,QWORD PTR [rsp+0x30]
   aa206:	48 89 d3             	mov    rbx,rdx
   aa209:	48 01 eb             	add    rbx,rbp
   aa20c:	0f 82 b0 02 00 00    	jb     aa4c2 <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x3e2>
   aa212:	4c 39 db             	cmp    rbx,r11
   aa215:	0f 87 a7 02 00 00    	ja     aa4c2 <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x3e2>
   aa21b:	49 8d 3c 2f          	lea    rdi,[r15+rbp*1]
   aa21f:	83 fa 10             	cmp    edx,0x10
   aa222:	0f 82 58 ff ff ff    	jb     aa180 <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0xa0>
   aa228:	83 fa 20             	cmp    edx,0x20
   aa22b:	73 13                	jae    aa240 <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x160>
   aa22d:	45 31 c0             	xor    r8d,r8d
   aa230:	e9 f4 00 00 00       	jmp    aa329 <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x249>
   aa235:	66 66 2e 0f 1f 84 00 	data16 cs nop WORD PTR [rax+rax*1+0x0]
   aa23c:	00 00 00 00 
   aa240:	48 8d 4a e0          	lea    rcx,[rdx-0x20]
   aa244:	49 89 c9             	mov    r9,rcx
   aa247:	49 c1 e9 05          	shr    r9,0x5
   aa24b:	49 ff c1             	inc    r9
   aa24e:	44 89 c8             	mov    eax,r9d
   aa251:	83 e0 03             	and    eax,0x3
   aa254:	48 83 f9 60          	cmp    rcx,0x60
   aa258:	73 0d                	jae    aa267 <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x187>
   aa25a:	b9 20 00 00 00       	mov    ecx,0x20
   aa25f:	45 31 c0             	xor    r8d,r8d
   aa262:	e9 99 00 00 00       	jmp    aa300 <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x220>
   aa267:	49 83 e1 fc          	and    r9,0xfffffffffffffffc
   aa26b:	4c 8d 56 60          	lea    r10,[rsi+0x60]
   aa26f:	49 8d 4f 60          	lea    rcx,[r15+0x60]
   aa273:	48 01 cd             	add    rbp,rcx
   aa276:	45 31 c0             	xor    r8d,r8d
   aa279:	0f 1f 80 00 00 00 00 	nop    DWORD PTR [rax+0x0]
   aa280:	4c 89 c1             	mov    rcx,r8
   aa283:	43 0f 10 44 02 a0    	movups xmm0,XMMWORD PTR [r10+r8*1-0x60]
   aa289:	43 0f 10 4c 02 b0    	movups xmm1,XMMWORD PTR [r10+r8*1-0x50]
   aa28f:	42 0f 11 4c 05 b0    	movups XMMWORD PTR [rbp+r8*1-0x50],xmm1
   aa295:	42 0f 11 44 05 a0    	movups XMMWORD PTR [rbp+r8*1-0x60],xmm0
   aa29b:	43 0f 10 44 02 c0    	movups xmm0,XMMWORD PTR [r10+r8*1-0x40]
   aa2a1:	43 0f 10 4c 02 d0    	movups xmm1,XMMWORD PTR [r10+r8*1-0x30]
   aa2a7:	42 0f 11 4c 05 d0    	movups XMMWORD PTR [rbp+r8*1-0x30],xmm1
   aa2ad:	42 0f 11 44 05 c0    	movups XMMWORD PTR [rbp+r8*1-0x40],xmm0
   aa2b3:	43 0f 10 44 02 e0    	movups xmm0,XMMWORD PTR [r10+r8*1-0x20]
   aa2b9:	43 0f 10 4c 02 f0    	movups xmm1,XMMWORD PTR [r10+r8*1-0x10]
   aa2bf:	42 0f 11 4c 05 f0    	movups XMMWORD PTR [rbp+r8*1-0x10],xmm1
   aa2c5:	42 0f 11 44 05 e0    	movups XMMWORD PTR [rbp+r8*1-0x20],xmm0
   aa2cb:	43 0f 10 04 02       	movups xmm0,XMMWORD PTR [r10+r8*1]
   aa2d0:	43 0f 10 4c 02 10    	movups xmm1,XMMWORD PTR [r10+r8*1+0x10]
   aa2d6:	42 0f 11 44 05 00    	movups XMMWORD PTR [rbp+r8*1+0x0],xmm0
   aa2dc:	42 0f 11 4c 05 10    	movups XMMWORD PTR [rbp+r8*1+0x10],xmm1
   aa2e2:	49 81 c0 80 00 00 00 	add    r8,0x80
   aa2e9:	49 83 c1 fc          	add    r9,0xfffffffffffffffc
   aa2ed:	75 91                	jne    aa280 <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x1a0>
   aa2ef:	48 85 c0             	test   rax,rax
   aa2f2:	74 35                	je     aa329 <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x249>
   aa2f4:	48 81 c1 a0 00 00 00 	add    rcx,0xa0
   aa2fb:	0f 1f 44 00 00       	nop    DWORD PTR [rax+rax*1+0x0]
   aa300:	42 0f 10 04 06       	movups xmm0,XMMWORD PTR [rsi+r8*1]
   aa305:	42 0f 10 4c 06 10    	movups xmm1,XMMWORD PTR [rsi+r8*1+0x10]
   aa30b:	42 0f 11 4c 07 10    	movups XMMWORD PTR [rdi+r8*1+0x10],xmm1
   aa311:	42 0f 11 04 07       	movups XMMWORD PTR [rdi+r8*1],xmm0
   aa316:	49 89 c8             	mov    r8,rcx
   aa319:	48 83 c1 20          	add    rcx,0x20
   aa31d:	48 ff c8             	dec    rax
   aa320:	75 de                	jne    aa300 <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x220>
   aa322:	48 83 c1 e0          	add    rcx,0xffffffffffffffe0
   aa326:	49 89 c8             	mov    r8,rcx
   aa329:	49 8d 40 10          	lea    rax,[r8+0x10]
   aa32d:	48 39 d0             	cmp    rax,rdx
   aa330:	77 0a                	ja     aa33c <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x25c>
   aa332:	42 0f 10 04 06       	movups xmm0,XMMWORD PTR [rsi+r8*1]
   aa337:	42 0f 11 04 07       	movups XMMWORD PTR [rdi+r8*1],xmm0
   aa33c:	0f 10 44 16 f0       	movups xmm0,XMMWORD PTR [rsi+rdx*1-0x10]
   aa341:	0f 11 44 17 f0       	movups XMMWORD PTR [rdi+rdx*1-0x10],xmm0
   aa346:	49 83 c5 02          	add    r13,0x2
   aa34a:	48 89 dd             	mov    rbp,rbx
   aa34d:	49 83 c4 fe          	add    r12,0xfffffffffffffffe
   aa351:	0f 85 45 fe ff ff    	jne    aa19c <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0xbc>
   aa357:	e9 70 01 00 00       	jmp    aa4cc <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x3ec>
   aa35c:	b0 01                	mov    al,0x1
   aa35e:	84 c0                	test   al,al
   aa360:	0f 84 98 fe ff ff    	je     aa1fe <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x11e>
   aa366:	48 8d 0d 3b e3 06 00 	lea    rcx,[rip+0x6e33b]        # 1186a8 <__frame_dummy_init_array_entry+0x1b18>
   aa36d:	48 89 f7             	mov    rdi,rsi
   aa370:	48 89 d6             	mov    rsi,rdx
   aa373:	48 8b 54 24 08       	mov    rdx,QWORD PTR [rsp+0x8]
   aa378:	e8 73 f4 02 00       	call   d97f0 <_RNvNtNtCskADBYZwJmSU_4core5slice5index16slice_index_fail>
   aa37d:	31 c0                	xor    eax,eax
   aa37f:	48 89 ea             	mov    rdx,rbp
   aa382:	48 83 c4 38          	add    rsp,0x38
   aa386:	5b                   	pop    rbx
   aa387:	41 5c                	pop    r12
   aa389:	41 5d                	pop    r13
   aa38b:	41 5e                	pop    r14
   aa38d:	41 5f                	pop    r15
   aa38f:	5d                   	pop    rbp
   aa390:	c3                   	ret
   aa391:	4c 8b 4f 20          	mov    r9,QWORD PTR [rdi+0x20]
   aa395:	4c 8b 77 28          	mov    r14,QWORD PTR [rdi+0x28]
   aa399:	4c 8b 97 e0 00 00 00 	mov    r10,QWORD PTR [rdi+0xe0]
   aa3a0:	48 8b 9f e8 00 00 00 	mov    rbx,QWORD PTR [rdi+0xe8]
   aa3a7:	31 ff                	xor    edi,edi
   aa3a9:	4c 89 7c 24 28       	mov    QWORD PTR [rsp+0x28],r15
   aa3ae:	48 89 5c 24 08       	mov    QWORD PTR [rsp+0x8],rbx
   aa3b3:	eb 3e                	jmp    aa3f3 <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x313>
   aa3b5:	66 66 2e 0f 1f 84 00 	data16 cs nop WORD PTR [rax+rax*1+0x0]
   aa3bc:	00 00 00 00 
   aa3c0:	25 ff 3f 00 00       	and    eax,0x3fff
   aa3c5:	89 f9                	mov    ecx,edi
   aa3c7:	81 e1 ff 1f 00 00    	and    ecx,0x1fff
   aa3cd:	48 8b 54 24 20       	mov    rdx,QWORD PTR [rsp+0x20]
   aa3d2:	0f 10 04 42          	movups xmm0,XMMWORD PTR [rdx+rax*2]
   aa3d6:	41 0f 11 04 0f       	movups XMMWORD PTR [r15+rcx*1],xmm0
   aa3db:	48 01 fd             	add    rbp,rdi
   aa3de:	49 83 c4 fe          	add    r12,0xfffffffffffffffe
   aa3e2:	49 83 c5 02          	add    r13,0x2
   aa3e6:	48 89 ef             	mov    rdi,rbp
   aa3e9:	49 83 fc 01          	cmp    r12,0x1
   aa3ed:	0f 86 54 fd ff ff    	jbe    aa147 <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x67>
   aa3f3:	41 0f b7 45 00       	movzx  eax,WORD PTR [r13+0x0]
   aa3f8:	48 89 c5             	mov    rbp,rax
   aa3fb:	48 83 e5 0f          	and    rbp,0xf
   aa3ff:	75 bf                	jne    aa3c0 <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x2e0>
   aa401:	c1 e8 04             	shr    eax,0x4
   aa404:	4c 39 f0             	cmp    rax,r14
   aa407:	0f 83 cc 00 00 00    	jae    aa4d9 <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x3f9>
   aa40d:	41 8b 34 c1          	mov    esi,DWORD PTR [r9+rax*8]
   aa411:	41 8b 54 c1 04       	mov    edx,DWORD PTR [r9+rax*8+0x4]
   aa416:	39 f2                	cmp    edx,esi
   aa418:	0f 82 bb 00 00 00    	jb     aa4d9 <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x3f9>
   aa41e:	48 39 d3             	cmp    rbx,rdx
   aa421:	0f 82 b2 00 00 00    	jb     aa4d9 <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x3f9>
   aa427:	48 29 f2             	sub    rdx,rsi
   aa42a:	48 8d 2c 3a          	lea    rbp,[rdx+rdi*1]
   aa42e:	48 81 fd ff 10 00 00 	cmp    rbp,0x10ff
   aa435:	0f 87 a5 00 00 00    	ja     aa4e0 <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x400>
   aa43b:	48 39 fd             	cmp    rbp,rdi
   aa43e:	0f 82 b5 00 00 00    	jb     aa4f9 <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x419>
   aa444:	4c 01 d6             	add    rsi,r10
   aa447:	4c 01 ff             	add    rdi,r15
   aa44a:	83 fa 10             	cmp    edx,0x10
   aa44d:	72 09                	jb     aa458 <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x378>
   aa44f:	83 fa 20             	cmp    edx,0x20
   aa452:	73 2a                	jae    aa47e <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x39e>
   aa454:	31 c0                	xor    eax,eax
   aa456:	eb 4a                	jmp    aa4a2 <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x3c2>
   aa458:	4d 89 cf             	mov    r15,r9
   aa45b:	4c 89 d3             	mov    rbx,r10
   aa45e:	ff 15 a4 2a 07 00    	call   QWORD PTR [rip+0x72aa4]        # 11cf08 <memcpy@GLIBC_2.14>
   aa464:	49 89 da             	mov    r10,rbx
   aa467:	48 8b 5c 24 08       	mov    rbx,QWORD PTR [rsp+0x8]
   aa46c:	4d 89 f9             	mov    r9,r15
   aa46f:	4c 8b 7c 24 28       	mov    r15,QWORD PTR [rsp+0x28]
   aa474:	4c 8b 5c 24 10       	mov    r11,QWORD PTR [rsp+0x10]
   aa479:	e9 60 ff ff ff       	jmp    aa3de <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x2fe>
   aa47e:	31 c9                	xor    ecx,ecx
   aa480:	0f 10 04 0e          	movups xmm0,XMMWORD PTR [rsi+rcx*1]
   aa484:	0f 10 4c 0e 10       	movups xmm1,XMMWORD PTR [rsi+rcx*1+0x10]
   aa489:	0f 11 4c 0f 10       	movups XMMWORD PTR [rdi+rcx*1+0x10],xmm1
   aa48e:	0f 11 04 0f          	movups XMMWORD PTR [rdi+rcx*1],xmm0
   aa492:	48 8d 41 20          	lea    rax,[rcx+0x20]
   aa496:	48 83 c1 40          	add    rcx,0x40
   aa49a:	48 39 d1             	cmp    rcx,rdx
   aa49d:	48 89 c1             	mov    rcx,rax
   aa4a0:	76 de                	jbe    aa480 <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x3a0>
   aa4a2:	48 8d 48 10          	lea    rcx,[rax+0x10]
   aa4a6:	48 39 d1             	cmp    rcx,rdx
   aa4a9:	77 08                	ja     aa4b3 <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x3d3>
   aa4ab:	0f 10 04 06          	movups xmm0,XMMWORD PTR [rsi+rax*1]
   aa4af:	0f 11 04 07          	movups XMMWORD PTR [rdi+rax*1],xmm0
   aa4b3:	0f 10 44 16 f0       	movups xmm0,XMMWORD PTR [rsi+rdx*1-0x10]
   aa4b8:	0f 11 44 17 f0       	movups XMMWORD PTR [rdi+rdx*1-0x10],xmm0
   aa4bd:	e9 1c ff ff ff       	jmp    aa3de <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x2fe>
   aa4c2:	48 89 dd             	mov    rbp,rbx
   aa4c5:	31 c0                	xor    eax,eax
   aa4c7:	e9 b3 fe ff ff       	jmp    aa37f <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x29f>
   aa4cc:	48 89 dd             	mov    rbp,rbx
   aa4cf:	b8 01 00 00 00       	mov    eax,0x1
   aa4d4:	e9 a6 fe ff ff       	jmp    aa37f <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x29f>
   aa4d9:	31 c0                	xor    eax,eax
   aa4db:	e9 9f fe ff ff       	jmp    aa37f <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x29f>
   aa4e0:	48 89 fd             	mov    rbp,rdi
   aa4e3:	e9 5f fc ff ff       	jmp    aa147 <_RNvMs_NtNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour7programNtB4_7Program16direct_addresses+0x67>
   aa4e8:	48 8d 0d d1 e1 06 00 	lea    rcx,[rip+0x6e1d1]        # 1186c0 <__frame_dummy_init_array_entry+0x1b30>
   aa4ef:	48 8b 54 24 18       	mov    rdx,QWORD PTR [rsp+0x18]
   aa4f4:	e8 f7 f2 02 00       	call   d97f0 <_RNvNtNtCskADBYZwJmSU_4core5slice5index16slice_index_fail>
   aa4f9:	48 8d 0d e0 f4 06 00 	lea    rcx,[rip+0x6f4e0]        # 1199e0 <__frame_dummy_init_array_entry+0x2e50>
   aa500:	ba 10 20 00 00       	mov    edx,0x2010
   aa505:	48 89 ee             	mov    rsi,rbp
   aa508:	e8 e3 f2 02 00       	call   d97f0 <_RNvNtNtCskADBYZwJmSU_4core5slice5index16slice_index_fail>
   aa50d:	48 8d 15 7c e1 06 00 	lea    rdx,[rip+0x6e17c]        # 118690 <__frame_dummy_init_array_entry+0x1b00>
   aa514:	48 8b 34 24          	mov    rsi,QWORD PTR [rsp]
   aa518:	e8 b4 f3 02 00       	call   d98d1 <_RNvNtCskADBYZwJmSU_4core9panicking18panic_bounds_check>

Disassembly of section .init:

Disassembly of section .fini:

Disassembly of section .plt:
