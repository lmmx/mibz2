00000000000100f0 <lookup::sweep::<false>>:
   100f0:	48 b8 f8 ff ff ff ff 	movabs rax,0x3ffffffffffffff8
   100f7:	ff ff 3f
   100fa:	4c 21 c0             	and    rax,r8
   100fd:	0f 84 16 01 00 00    	je     10219 <lookup::sweep::<false>+0x129>
   10103:	55                   	push   rbp
   10104:	41 57                	push   r15
   10106:	41 56                	push   r14
   10108:	41 55                	push   r13
   1010a:	41 54                	push   r12
   1010c:	53                   	push   rbx
   1010d:	44 8b 02             	mov    r8d,DWORD PTR [rdx]
   10110:	44 8b 4a 04          	mov    r9d,DWORD PTR [rdx+0x4]
   10114:	44 8b 52 08          	mov    r10d,DWORD PTR [rdx+0x8]
   10118:	44 8b 5a 0c          	mov    r11d,DWORD PTR [rdx+0xc]
   1011c:	8b 5a 10             	mov    ebx,DWORD PTR [rdx+0x10]
   1011f:	44 8b 72 14          	mov    r14d,DWORD PTR [rdx+0x14]
   10123:	44 8b 7a 18          	mov    r15d,DWORD PTR [rdx+0x18]
   10127:	44 8b 62 1c          	mov    r12d,DWORD PTR [rdx+0x1c]
   1012b:	45 31 ed             	xor    r13d,r13d
   1012e:	66 90                	xchg   ax,ax
   10130:	44 89 c5             	mov    ebp,r8d
   10133:	c1 ed 14             	shr    ebp,0x14
   10136:	66 42 89 2c 69       	mov    WORD PTR [rcx+r13*2],bp
   1013b:	41 81 e0 ff ff 0f 00 	and    r8d,0xfffff
   10142:	46 8b 04 86          	mov    r8d,DWORD PTR [rsi+r8*4]
   10146:	44 89 cd             	mov    ebp,r9d
   10149:	c1 ed 14             	shr    ebp,0x14
   1014c:	66 42 89 6c 69 02    	mov    WORD PTR [rcx+r13*2+0x2],bp
   10152:	41 81 e1 ff ff 0f 00 	and    r9d,0xfffff
   10159:	46 8b 0c 8e          	mov    r9d,DWORD PTR [rsi+r9*4]
   1015d:	44 89 d5             	mov    ebp,r10d
   10160:	c1 ed 14             	shr    ebp,0x14
   10163:	66 42 89 6c 69 04    	mov    WORD PTR [rcx+r13*2+0x4],bp
   10169:	41 81 e2 ff ff 0f 00 	and    r10d,0xfffff
   10170:	46 8b 14 96          	mov    r10d,DWORD PTR [rsi+r10*4]
   10174:	44 89 dd             	mov    ebp,r11d
   10177:	c1 ed 14             	shr    ebp,0x14
   1017a:	66 42 89 6c 69 06    	mov    WORD PTR [rcx+r13*2+0x6],bp
   10180:	41 81 e3 ff ff 0f 00 	and    r11d,0xfffff
   10187:	46 8b 1c 9e          	mov    r11d,DWORD PTR [rsi+r11*4]
   1018b:	89 dd                	mov    ebp,ebx
   1018d:	c1 ed 14             	shr    ebp,0x14
   10190:	66 42 89 6c 69 08    	mov    WORD PTR [rcx+r13*2+0x8],bp
   10196:	81 e3 ff ff 0f 00    	and    ebx,0xfffff
   1019c:	8b 1c 9e             	mov    ebx,DWORD PTR [rsi+rbx*4]
   1019f:	44 89 f5             	mov    ebp,r14d
   101a2:	c1 ed 14             	shr    ebp,0x14
   101a5:	66 42 89 6c 69 0a    	mov    WORD PTR [rcx+r13*2+0xa],bp
   101ab:	41 81 e6 ff ff 0f 00 	and    r14d,0xfffff
   101b2:	46 8b 34 b6          	mov    r14d,DWORD PTR [rsi+r14*4]
   101b6:	44 89 fd             	mov    ebp,r15d
   101b9:	c1 ed 14             	shr    ebp,0x14
   101bc:	66 42 89 6c 69 0c    	mov    WORD PTR [rcx+r13*2+0xc],bp
   101c2:	41 81 e7 ff ff 0f 00 	and    r15d,0xfffff
   101c9:	46 8b 3c be          	mov    r15d,DWORD PTR [rsi+r15*4]
   101cd:	44 89 e5             	mov    ebp,r12d
   101d0:	c1 ed 14             	shr    ebp,0x14
   101d3:	66 42 89 6c 69 0e    	mov    WORD PTR [rcx+r13*2+0xe],bp
   101d9:	41 81 e4 ff ff 0f 00 	and    r12d,0xfffff
   101e0:	46 8b 24 a6          	mov    r12d,DWORD PTR [rsi+r12*4]
   101e4:	49 83 c5 08          	add    r13,0x8
   101e8:	4c 39 e8             	cmp    rax,r13
   101eb:	0f 85 3f ff ff ff    	jne    10130 <lookup::sweep::<false>+0x40>
   101f1:	44 89 02             	mov    DWORD PTR [rdx],r8d
   101f4:	44 89 4a 04          	mov    DWORD PTR [rdx+0x4],r9d
   101f8:	44 89 52 08          	mov    DWORD PTR [rdx+0x8],r10d
   101fc:	44 89 5a 0c          	mov    DWORD PTR [rdx+0xc],r11d
   10200:	89 5a 10             	mov    DWORD PTR [rdx+0x10],ebx
   10203:	44 89 72 14          	mov    DWORD PTR [rdx+0x14],r14d
   10207:	44 89 7a 18          	mov    DWORD PTR [rdx+0x18],r15d
   1020b:	44 89 62 1c          	mov    DWORD PTR [rdx+0x1c],r12d
   1020f:	5b                   	pop    rbx
   10210:	41 5c                	pop    r12
   10212:	41 5d                	pop    r13
   10214:	41 5e                	pop    r14
   10216:	41 5f                	pop    r15
   10218:	5d                   	pop    rbp
   10219:	8b 02                	mov    eax,DWORD PTR [rdx]
   1021b:	8b 4a 04             	mov    ecx,DWORD PTR [rdx+0x4]
   1021e:	8b 72 08             	mov    esi,DWORD PTR [rdx+0x8]
   10221:	44 8b 42 0c          	mov    r8d,DWORD PTR [rdx+0xc]
   10225:	44 8b 4a 10          	mov    r9d,DWORD PTR [rdx+0x10]
   10229:	44 89 4f 10          	mov    DWORD PTR [rdi+0x10],r9d
   1022d:	44 8b 4a 14          	mov    r9d,DWORD PTR [rdx+0x14]
   10231:	44 89 4f 14          	mov    DWORD PTR [rdi+0x14],r9d
   10235:	44 8b 4a 18          	mov    r9d,DWORD PTR [rdx+0x18]
   10239:	44 89 4f 18          	mov    DWORD PTR [rdi+0x18],r9d
   1023d:	8b 52 1c             	mov    edx,DWORD PTR [rdx+0x1c]
   10240:	89 57 1c             	mov    DWORD PTR [rdi+0x1c],edx
   10243:	89 07                	mov    DWORD PTR [rdi],eax
   10245:	89 4f 04             	mov    DWORD PTR [rdi+0x4],ecx
   10248:	89 77 08             	mov    DWORD PTR [rdi+0x8],esi
   1024b:	44 89 47 0c          	mov    DWORD PTR [rdi+0xc],r8d
   1024f:	c3                   	ret
0000000000010250 <lookup::sweep::<true>>:
   10250:	55                   	push   rbp
   10251:	41 57                	push   r15
   10253:	41 56                	push   r14
   10255:	41 55                	push   r13
   10257:	41 54                	push   r12
   10259:	53                   	push   rbx
   1025a:	49 bc f8 ff ff ff ff 	movabs r12,0x3ffffffffffffff8
   10261:	ff ff 3f
   10264:	4d 21 cc             	and    r12,r9
   10267:	0f 84 74 01 00 00    	je     103e1 <lookup::sweep::<true>+0x191>
   1026d:	48 89 7c 24 f8       	mov    QWORD PTR [rsp-0x8],rdi
   10272:	44 8b 49 08          	mov    r9d,DWORD PTR [rcx+0x8]
   10276:	44 8b 51 0c          	mov    r10d,DWORD PTR [rcx+0xc]
   1027a:	44 8b 59 10          	mov    r11d,DWORD PTR [rcx+0x10]
   1027e:	8b 59 14             	mov    ebx,DWORD PTR [rcx+0x14]
   10281:	44 8b 71 18          	mov    r14d,DWORD PTR [rcx+0x18]
   10285:	8b 01                	mov    eax,DWORD PTR [rcx]
   10287:	44 8b 69 04          	mov    r13d,DWORD PTR [rcx+0x4]
   1028b:	48 89 cf             	mov    rdi,rcx
   1028e:	44 8b 79 1c          	mov    r15d,DWORD PTR [rcx+0x1c]
   10292:	31 ed                	xor    ebp,ebp
   10294:	4c 89 e1             	mov    rcx,r12
   10297:	66 0f 1f 84 00 00 00 	nop    WORD PTR [rax+rax*1+0x0]
   1029e:	00 00
   102a0:	41 89 c4             	mov    r12d,eax
   102a3:	41 c1 ec 13          	shr    r12d,0x13
   102a7:	66 45 89 24 68       	mov    WORD PTR [r8+rbp*2],r12w
   102ac:	25 ff ff 07 00       	and    eax,0x7ffff
   102b1:	42 03 04 a2          	add    eax,DWORD PTR [rdx+r12*4]
   102b5:	25 ff ff 0f 00       	and    eax,0xfffff
   102ba:	8b 04 86             	mov    eax,DWORD PTR [rsi+rax*4]
   102bd:	45 89 ec             	mov    r12d,r13d
   102c0:	41 c1 ec 13          	shr    r12d,0x13
   102c4:	66 45 89 64 68 02    	mov    WORD PTR [r8+rbp*2+0x2],r12w
   102ca:	41 81 e5 ff ff 07 00 	and    r13d,0x7ffff
   102d1:	46 03 2c a2          	add    r13d,DWORD PTR [rdx+r12*4]
   102d5:	41 81 e5 ff ff 0f 00 	and    r13d,0xfffff
   102dc:	46 8b 2c ae          	mov    r13d,DWORD PTR [rsi+r13*4]
   102e0:	45 89 cc             	mov    r12d,r9d
   102e3:	41 c1 ec 13          	shr    r12d,0x13
   102e7:	66 45 89 64 68 04    	mov    WORD PTR [r8+rbp*2+0x4],r12w
   102ed:	41 81 e1 ff ff 07 00 	and    r9d,0x7ffff
   102f4:	46 03 0c a2          	add    r9d,DWORD PTR [rdx+r12*4]
   102f8:	41 81 e1 ff ff 0f 00 	and    r9d,0xfffff
   102ff:	46 8b 0c 8e          	mov    r9d,DWORD PTR [rsi+r9*4]
   10303:	45 89 d4             	mov    r12d,r10d
   10306:	41 c1 ec 13          	shr    r12d,0x13
   1030a:	66 45 89 64 68 06    	mov    WORD PTR [r8+rbp*2+0x6],r12w
   10310:	41 81 e2 ff ff 07 00 	and    r10d,0x7ffff
   10317:	46 03 14 a2          	add    r10d,DWORD PTR [rdx+r12*4]
   1031b:	41 81 e2 ff ff 0f 00 	and    r10d,0xfffff
   10322:	46 8b 14 96          	mov    r10d,DWORD PTR [rsi+r10*4]
   10326:	45 89 dc             	mov    r12d,r11d
   10329:	41 c1 ec 13          	shr    r12d,0x13
   1032d:	66 45 89 64 68 08    	mov    WORD PTR [r8+rbp*2+0x8],r12w
   10333:	41 81 e3 ff ff 07 00 	and    r11d,0x7ffff
   1033a:	46 03 1c a2          	add    r11d,DWORD PTR [rdx+r12*4]
   1033e:	41 81 e3 ff ff 0f 00 	and    r11d,0xfffff
   10345:	46 8b 1c 9e          	mov    r11d,DWORD PTR [rsi+r11*4]
   10349:	41 89 dc             	mov    r12d,ebx
   1034c:	41 c1 ec 13          	shr    r12d,0x13
   10350:	66 45 89 64 68 0a    	mov    WORD PTR [r8+rbp*2+0xa],r12w
   10356:	81 e3 ff ff 07 00    	and    ebx,0x7ffff
   1035c:	42 03 1c a2          	add    ebx,DWORD PTR [rdx+r12*4]
   10360:	81 e3 ff ff 0f 00    	and    ebx,0xfffff
   10366:	8b 1c 9e             	mov    ebx,DWORD PTR [rsi+rbx*4]
   10369:	45 89 f4             	mov    r12d,r14d
   1036c:	41 c1 ec 13          	shr    r12d,0x13
   10370:	66 45 89 64 68 0c    	mov    WORD PTR [r8+rbp*2+0xc],r12w
   10376:	41 81 e6 ff ff 07 00 	and    r14d,0x7ffff
   1037d:	46 03 34 a2          	add    r14d,DWORD PTR [rdx+r12*4]
   10381:	41 81 e6 ff ff 0f 00 	and    r14d,0xfffff
   10388:	46 8b 34 b6          	mov    r14d,DWORD PTR [rsi+r14*4]
   1038c:	45 89 fc             	mov    r12d,r15d
   1038f:	41 c1 ec 13          	shr    r12d,0x13
   10393:	66 45 89 64 68 0e    	mov    WORD PTR [r8+rbp*2+0xe],r12w
   10399:	41 81 e7 ff ff 07 00 	and    r15d,0x7ffff
   103a0:	46 03 3c a2          	add    r15d,DWORD PTR [rdx+r12*4]
   103a4:	41 81 e7 ff ff 0f 00 	and    r15d,0xfffff
   103ab:	46 8b 3c be          	mov    r15d,DWORD PTR [rsi+r15*4]
   103af:	48 83 c5 08          	add    rbp,0x8
   103b3:	48 39 e9             	cmp    rcx,rbp
   103b6:	0f 85 e4 fe ff ff    	jne    102a0 <lookup::sweep::<true>+0x50>
   103bc:	48 89 f9             	mov    rcx,rdi
   103bf:	89 07                	mov    DWORD PTR [rdi],eax
   103c1:	44 89 6f 04          	mov    DWORD PTR [rdi+0x4],r13d
   103c5:	44 89 4f 08          	mov    DWORD PTR [rdi+0x8],r9d
   103c9:	44 89 57 0c          	mov    DWORD PTR [rdi+0xc],r10d
   103cd:	44 89 5f 10          	mov    DWORD PTR [rdi+0x10],r11d
   103d1:	89 5f 14             	mov    DWORD PTR [rdi+0x14],ebx
   103d4:	44 89 77 18          	mov    DWORD PTR [rdi+0x18],r14d
   103d8:	44 89 7f 1c          	mov    DWORD PTR [rdi+0x1c],r15d
   103dc:	48 8b 7c 24 f8       	mov    rdi,QWORD PTR [rsp-0x8]
   103e1:	8b 01                	mov    eax,DWORD PTR [rcx]
   103e3:	8b 51 04             	mov    edx,DWORD PTR [rcx+0x4]
   103e6:	8b 71 08             	mov    esi,DWORD PTR [rcx+0x8]
   103e9:	44 8b 41 0c          	mov    r8d,DWORD PTR [rcx+0xc]
   103ed:	44 8b 49 10          	mov    r9d,DWORD PTR [rcx+0x10]
   103f1:	44 89 4f 10          	mov    DWORD PTR [rdi+0x10],r9d
   103f5:	44 8b 49 14          	mov    r9d,DWORD PTR [rcx+0x14]
   103f9:	44 89 4f 14          	mov    DWORD PTR [rdi+0x14],r9d
   103fd:	44 8b 49 18          	mov    r9d,DWORD PTR [rcx+0x18]
   10401:	44 89 4f 18          	mov    DWORD PTR [rdi+0x18],r9d
   10405:	8b 49 1c             	mov    ecx,DWORD PTR [rcx+0x1c]
   10408:	89 4f 1c             	mov    DWORD PTR [rdi+0x1c],ecx
   1040b:	89 07                	mov    DWORD PTR [rdi],eax
   1040d:	89 57 04             	mov    DWORD PTR [rdi+0x4],edx
   10410:	89 77 08             	mov    DWORD PTR [rdi+0x8],esi
   10413:	44 89 47 0c          	mov    DWORD PTR [rdi+0xc],r8d
   10417:	5b                   	pop    rbx
   10418:	41 5c                	pop    r12
   1041a:	41 5d                	pop    r13
   1041c:	41 5e                	pop    r14
   1041e:	41 5f                	pop    r15
   10420:	5d                   	pop    rbp
   10421:	c3                   	ret
   10422:	cc                   	int3
   10423:	cc                   	int3
   10424:	cc                   	int3
   10425:	cc                   	int3
   10426:	cc                   	int3
   10427:	cc                   	int3
   10428:	cc                   	int3
   10429:	cc                   	int3
   1042a:	cc                   	int3
   1042b:	cc                   	int3
   1042c:	cc                   	int3
   1042d:	cc                   	int3
   1042e:	cc                   	int3
   1042f:	cc                   	int3
