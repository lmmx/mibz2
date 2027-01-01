0000000000011120 <lookup::sweep::<false>>:
   11120:	48 b8 f8 ff ff ff ff 	movabs rax,0x3ffffffffffffff8
   11127:	ff ff 3f
   1112a:	4c 21 c0             	and    rax,r8
   1112d:	0f 84 1e 01 00 00    	je     11251 <lookup::sweep::<false>+0x131>
   11133:	55                   	push   rbp
   11134:	41 57                	push   r15
   11136:	41 56                	push   r14
   11138:	41 55                	push   r13
   1113a:	41 54                	push   r12
   1113c:	53                   	push   rbx
   1113d:	44 8b 02             	mov    r8d,DWORD PTR [rdx]
   11140:	44 8b 4a 04          	mov    r9d,DWORD PTR [rdx+0x4]
   11144:	44 8b 52 08          	mov    r10d,DWORD PTR [rdx+0x8]
   11148:	44 8b 5a 0c          	mov    r11d,DWORD PTR [rdx+0xc]
   1114c:	8b 5a 10             	mov    ebx,DWORD PTR [rdx+0x10]
   1114f:	44 8b 72 14          	mov    r14d,DWORD PTR [rdx+0x14]
   11153:	44 8b 7a 18          	mov    r15d,DWORD PTR [rdx+0x18]
   11157:	44 8b 62 1c          	mov    r12d,DWORD PTR [rdx+0x1c]
   1115b:	45 31 ed             	xor    r13d,r13d
   1115e:	66 90                	xchg   ax,ax
   11160:	44 89 c5             	mov    ebp,r8d
   11163:	c1 ed 14             	shr    ebp,0x14
   11166:	66 42 89 2c 69       	mov    WORD PTR [rcx+r13*2],bp
   1116b:	41 81 e0 ff ff 0f 00 	and    r8d,0xfffff
   11172:	46 8b 04 86          	mov    r8d,DWORD PTR [rsi+r8*4]
   11176:	44 89 cd             	mov    ebp,r9d
   11179:	c1 ed 14             	shr    ebp,0x14
   1117c:	66 42 89 6c 69 02    	mov    WORD PTR [rcx+r13*2+0x2],bp
   11182:	41 81 e1 ff ff 0f 00 	and    r9d,0xfffff
   11189:	46 8b 0c 8e          	mov    r9d,DWORD PTR [rsi+r9*4]
   1118d:	44 89 d5             	mov    ebp,r10d
   11190:	c1 ed 14             	shr    ebp,0x14
   11193:	66 42 89 6c 69 04    	mov    WORD PTR [rcx+r13*2+0x4],bp
   11199:	41 81 e2 ff ff 0f 00 	and    r10d,0xfffff
   111a0:	46 8b 14 96          	mov    r10d,DWORD PTR [rsi+r10*4]
   111a4:	44 89 dd             	mov    ebp,r11d
   111a7:	c1 ed 14             	shr    ebp,0x14
   111aa:	66 42 89 6c 69 06    	mov    WORD PTR [rcx+r13*2+0x6],bp
   111b0:	41 81 e3 ff ff 0f 00 	and    r11d,0xfffff
   111b7:	46 8b 1c 9e          	mov    r11d,DWORD PTR [rsi+r11*4]
   111bb:	89 dd                	mov    ebp,ebx
   111bd:	c1 ed 14             	shr    ebp,0x14
   111c0:	66 42 89 6c 69 08    	mov    WORD PTR [rcx+r13*2+0x8],bp
   111c6:	81 e3 ff ff 0f 00    	and    ebx,0xfffff
   111cc:	8b 1c 9e             	mov    ebx,DWORD PTR [rsi+rbx*4]
   111cf:	44 89 f5             	mov    ebp,r14d
   111d2:	c1 ed 14             	shr    ebp,0x14
   111d5:	66 42 89 6c 69 0a    	mov    WORD PTR [rcx+r13*2+0xa],bp
   111db:	41 81 e6 ff ff 0f 00 	and    r14d,0xfffff
   111e2:	46 8b 34 b6          	mov    r14d,DWORD PTR [rsi+r14*4]
   111e6:	44 89 fd             	mov    ebp,r15d
   111e9:	c1 ed 14             	shr    ebp,0x14
   111ec:	66 42 89 6c 69 0c    	mov    WORD PTR [rcx+r13*2+0xc],bp
   111f2:	41 81 e7 ff ff 0f 00 	and    r15d,0xfffff
   111f9:	46 8b 3c be          	mov    r15d,DWORD PTR [rsi+r15*4]
   111fd:	44 89 e5             	mov    ebp,r12d
   11200:	c1 ed 14             	shr    ebp,0x14
   11203:	66 42 89 6c 69 0e    	mov    WORD PTR [rcx+r13*2+0xe],bp
   11209:	41 81 e4 ff ff 0f 00 	and    r12d,0xfffff
   11210:	46 8b 24 a6          	mov    r12d,DWORD PTR [rsi+r12*4]
   11214:	49 83 c5 08          	add    r13,0x8
   11218:	0f 1f 84 00 00 00 00 	nop    DWORD PTR [rax+rax*1+0x0]
   1121f:	00
   11220:	4c 39 e8             	cmp    rax,r13
   11223:	0f 85 37 ff ff ff    	jne    11160 <lookup::sweep::<false>+0x40>
   11229:	44 89 02             	mov    DWORD PTR [rdx],r8d
   1122c:	44 89 4a 04          	mov    DWORD PTR [rdx+0x4],r9d
   11230:	44 89 52 08          	mov    DWORD PTR [rdx+0x8],r10d
   11234:	44 89 5a 0c          	mov    DWORD PTR [rdx+0xc],r11d
   11238:	89 5a 10             	mov    DWORD PTR [rdx+0x10],ebx
   1123b:	44 89 72 14          	mov    DWORD PTR [rdx+0x14],r14d
   1123f:	44 89 7a 18          	mov    DWORD PTR [rdx+0x18],r15d
   11243:	44 89 62 1c          	mov    DWORD PTR [rdx+0x1c],r12d
   11247:	5b                   	pop    rbx
   11248:	41 5c                	pop    r12
   1124a:	41 5d                	pop    r13
   1124c:	41 5e                	pop    r14
   1124e:	41 5f                	pop    r15
   11250:	5d                   	pop    rbp
   11251:	8b 02                	mov    eax,DWORD PTR [rdx]
   11253:	8b 4a 04             	mov    ecx,DWORD PTR [rdx+0x4]
   11256:	8b 72 08             	mov    esi,DWORD PTR [rdx+0x8]
   11259:	44 8b 42 0c          	mov    r8d,DWORD PTR [rdx+0xc]
   1125d:	44 8b 4a 10          	mov    r9d,DWORD PTR [rdx+0x10]
   11261:	44 89 4f 10          	mov    DWORD PTR [rdi+0x10],r9d
   11265:	44 8b 4a 14          	mov    r9d,DWORD PTR [rdx+0x14]
   11269:	44 89 4f 14          	mov    DWORD PTR [rdi+0x14],r9d
   1126d:	44 8b 4a 18          	mov    r9d,DWORD PTR [rdx+0x18]
   11271:	44 89 4f 18          	mov    DWORD PTR [rdi+0x18],r9d
   11275:	8b 52 1c             	mov    edx,DWORD PTR [rdx+0x1c]
   11278:	89 57 1c             	mov    DWORD PTR [rdi+0x1c],edx
   1127b:	89 07                	mov    DWORD PTR [rdi],eax
   1127d:	89 4f 04             	mov    DWORD PTR [rdi+0x4],ecx
   11280:	89 77 08             	mov    DWORD PTR [rdi+0x8],esi
   11283:	44 89 47 0c          	mov    DWORD PTR [rdi+0xc],r8d
   11287:	c3                   	ret
   11288:	cc                   	int3
   11289:	cc                   	int3
   1128a:	cc                   	int3
   1128b:	cc                   	int3
   1128c:	cc                   	int3
   1128d:	cc                   	int3
   1128e:	cc                   	int3
   1128f:	cc                   	int3
   11290:	cc                   	int3
   11291:	cc                   	int3
   11292:	cc                   	int3
   11293:	cc                   	int3
   11294:	cc                   	int3
   11295:	cc                   	int3
   11296:	cc                   	int3
   11297:	cc                   	int3
   11298:	cc                   	int3
   11299:	cc                   	int3
   1129a:	cc                   	int3
   1129b:	cc                   	int3
   1129c:	cc                   	int3
   1129d:	cc                   	int3
   1129e:	cc                   	int3
   1129f:	cc                   	int3
00000000000112a0 <lookup::sweep::<true>>:
   112a0:	55                   	push   rbp
   112a1:	41 57                	push   r15
   112a3:	41 56                	push   r14
   112a5:	41 55                	push   r13
   112a7:	41 54                	push   r12
   112a9:	53                   	push   rbx
   112aa:	49 bc f8 ff ff ff ff 	movabs r12,0x3ffffffffffffff8
   112b1:	ff ff 3f
   112b4:	4d 21 cc             	and    r12,r9
   112b7:	0f 84 74 01 00 00    	je     11431 <lookup::sweep::<true>+0x191>
   112bd:	48 89 7c 24 f8       	mov    QWORD PTR [rsp-0x8],rdi
   112c2:	44 8b 49 08          	mov    r9d,DWORD PTR [rcx+0x8]
   112c6:	44 8b 51 0c          	mov    r10d,DWORD PTR [rcx+0xc]
   112ca:	44 8b 59 10          	mov    r11d,DWORD PTR [rcx+0x10]
   112ce:	8b 59 14             	mov    ebx,DWORD PTR [rcx+0x14]
   112d1:	44 8b 71 18          	mov    r14d,DWORD PTR [rcx+0x18]
   112d5:	8b 01                	mov    eax,DWORD PTR [rcx]
   112d7:	44 8b 69 04          	mov    r13d,DWORD PTR [rcx+0x4]
   112db:	48 89 cf             	mov    rdi,rcx
   112de:	44 8b 79 1c          	mov    r15d,DWORD PTR [rcx+0x1c]
   112e2:	31 ed                	xor    ebp,ebp
   112e4:	4c 89 e1             	mov    rcx,r12
   112e7:	66 0f 1f 84 00 00 00 	nop    WORD PTR [rax+rax*1+0x0]
   112ee:	00 00
   112f0:	41 89 c4             	mov    r12d,eax
   112f3:	41 c1 ec 13          	shr    r12d,0x13
   112f7:	66 45 89 24 68       	mov    WORD PTR [r8+rbp*2],r12w
   112fc:	25 ff ff 07 00       	and    eax,0x7ffff
   11301:	42 03 04 a2          	add    eax,DWORD PTR [rdx+r12*4]
   11305:	25 ff ff 0f 00       	and    eax,0xfffff
   1130a:	8b 04 86             	mov    eax,DWORD PTR [rsi+rax*4]
   1130d:	45 89 ec             	mov    r12d,r13d
   11310:	41 c1 ec 13          	shr    r12d,0x13
   11314:	66 45 89 64 68 02    	mov    WORD PTR [r8+rbp*2+0x2],r12w
   1131a:	41 81 e5 ff ff 07 00 	and    r13d,0x7ffff
   11321:	46 03 2c a2          	add    r13d,DWORD PTR [rdx+r12*4]
   11325:	41 81 e5 ff ff 0f 00 	and    r13d,0xfffff
   1132c:	46 8b 2c ae          	mov    r13d,DWORD PTR [rsi+r13*4]
   11330:	45 89 cc             	mov    r12d,r9d
   11333:	41 c1 ec 13          	shr    r12d,0x13
   11337:	66 45 89 64 68 04    	mov    WORD PTR [r8+rbp*2+0x4],r12w
   1133d:	41 81 e1 ff ff 07 00 	and    r9d,0x7ffff
   11344:	46 03 0c a2          	add    r9d,DWORD PTR [rdx+r12*4]
   11348:	41 81 e1 ff ff 0f 00 	and    r9d,0xfffff
   1134f:	46 8b 0c 8e          	mov    r9d,DWORD PTR [rsi+r9*4]
   11353:	45 89 d4             	mov    r12d,r10d
   11356:	41 c1 ec 13          	shr    r12d,0x13
   1135a:	66 45 89 64 68 06    	mov    WORD PTR [r8+rbp*2+0x6],r12w
   11360:	41 81 e2 ff ff 07 00 	and    r10d,0x7ffff
   11367:	46 03 14 a2          	add    r10d,DWORD PTR [rdx+r12*4]
   1136b:	41 81 e2 ff ff 0f 00 	and    r10d,0xfffff
   11372:	46 8b 14 96          	mov    r10d,DWORD PTR [rsi+r10*4]
   11376:	45 89 dc             	mov    r12d,r11d
   11379:	41 c1 ec 13          	shr    r12d,0x13
   1137d:	66 45 89 64 68 08    	mov    WORD PTR [r8+rbp*2+0x8],r12w
   11383:	41 81 e3 ff ff 07 00 	and    r11d,0x7ffff
   1138a:	46 03 1c a2          	add    r11d,DWORD PTR [rdx+r12*4]
   1138e:	41 81 e3 ff ff 0f 00 	and    r11d,0xfffff
   11395:	46 8b 1c 9e          	mov    r11d,DWORD PTR [rsi+r11*4]
   11399:	41 89 dc             	mov    r12d,ebx
   1139c:	41 c1 ec 13          	shr    r12d,0x13
   113a0:	66 45 89 64 68 0a    	mov    WORD PTR [r8+rbp*2+0xa],r12w
   113a6:	81 e3 ff ff 07 00    	and    ebx,0x7ffff
   113ac:	42 03 1c a2          	add    ebx,DWORD PTR [rdx+r12*4]
   113b0:	81 e3 ff ff 0f 00    	and    ebx,0xfffff
   113b6:	8b 1c 9e             	mov    ebx,DWORD PTR [rsi+rbx*4]
   113b9:	45 89 f4             	mov    r12d,r14d
   113bc:	41 c1 ec 13          	shr    r12d,0x13
   113c0:	66 45 89 64 68 0c    	mov    WORD PTR [r8+rbp*2+0xc],r12w
   113c6:	41 81 e6 ff ff 07 00 	and    r14d,0x7ffff
   113cd:	46 03 34 a2          	add    r14d,DWORD PTR [rdx+r12*4]
   113d1:	41 81 e6 ff ff 0f 00 	and    r14d,0xfffff
   113d8:	46 8b 34 b6          	mov    r14d,DWORD PTR [rsi+r14*4]
   113dc:	45 89 fc             	mov    r12d,r15d
   113df:	41 c1 ec 13          	shr    r12d,0x13
   113e3:	66 45 89 64 68 0e    	mov    WORD PTR [r8+rbp*2+0xe],r12w
   113e9:	41 81 e7 ff ff 07 00 	and    r15d,0x7ffff
   113f0:	46 03 3c a2          	add    r15d,DWORD PTR [rdx+r12*4]
   113f4:	41 81 e7 ff ff 0f 00 	and    r15d,0xfffff
   113fb:	46 8b 3c be          	mov    r15d,DWORD PTR [rsi+r15*4]
   113ff:	48 83 c5 08          	add    rbp,0x8
   11403:	48 39 e9             	cmp    rcx,rbp
   11406:	0f 85 e4 fe ff ff    	jne    112f0 <lookup::sweep::<true>+0x50>
   1140c:	48 89 f9             	mov    rcx,rdi
   1140f:	89 07                	mov    DWORD PTR [rdi],eax
   11411:	44 89 6f 04          	mov    DWORD PTR [rdi+0x4],r13d
   11415:	44 89 4f 08          	mov    DWORD PTR [rdi+0x8],r9d
   11419:	44 89 57 0c          	mov    DWORD PTR [rdi+0xc],r10d
   1141d:	44 89 5f 10          	mov    DWORD PTR [rdi+0x10],r11d
   11421:	89 5f 14             	mov    DWORD PTR [rdi+0x14],ebx
   11424:	44 89 77 18          	mov    DWORD PTR [rdi+0x18],r14d
   11428:	44 89 7f 1c          	mov    DWORD PTR [rdi+0x1c],r15d
   1142c:	48 8b 7c 24 f8       	mov    rdi,QWORD PTR [rsp-0x8]
   11431:	8b 01                	mov    eax,DWORD PTR [rcx]
   11433:	8b 51 04             	mov    edx,DWORD PTR [rcx+0x4]
   11436:	8b 71 08             	mov    esi,DWORD PTR [rcx+0x8]
   11439:	44 8b 41 0c          	mov    r8d,DWORD PTR [rcx+0xc]
   1143d:	44 8b 49 10          	mov    r9d,DWORD PTR [rcx+0x10]
   11441:	44 89 4f 10          	mov    DWORD PTR [rdi+0x10],r9d
   11445:	44 8b 49 14          	mov    r9d,DWORD PTR [rcx+0x14]
   11449:	44 89 4f 14          	mov    DWORD PTR [rdi+0x14],r9d
   1144d:	44 8b 49 18          	mov    r9d,DWORD PTR [rcx+0x18]
   11451:	44 89 4f 18          	mov    DWORD PTR [rdi+0x18],r9d
   11455:	8b 49 1c             	mov    ecx,DWORD PTR [rcx+0x1c]
   11458:	89 4f 1c             	mov    DWORD PTR [rdi+0x1c],ecx
   1145b:	89 07                	mov    DWORD PTR [rdi],eax
   1145d:	89 57 04             	mov    DWORD PTR [rdi+0x4],edx
   11460:	89 77 08             	mov    DWORD PTR [rdi+0x8],esi
   11463:	44 89 47 0c          	mov    DWORD PTR [rdi+0xc],r8d
   11467:	5b                   	pop    rbx
   11468:	41 5c                	pop    r12
   1146a:	41 5d                	pop    r13
   1146c:	41 5e                	pop    r14
   1146e:	41 5f                	pop    r15
   11470:	5d                   	pop    rbp
   11471:	c3                   	ret
   11472:	cc                   	int3
   11473:	cc                   	int3
   11474:	cc                   	int3
   11475:	cc                   	int3
   11476:	cc                   	int3
   11477:	cc                   	int3
   11478:	cc                   	int3
   11479:	cc                   	int3
   1147a:	cc                   	int3
   1147b:	cc                   	int3
   1147c:	cc                   	int3
   1147d:	cc                   	int3
   1147e:	cc                   	int3
   1147f:	cc                   	int3
