
/workspace/scratch/fr-direct:     file format elf64-x86-64


Disassembly of section .text:

00000000000c8c80 <_RNvNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour22spell_inline_long_avx2>:
   c8c80:	55                   	push   rbp
   c8c81:	41 57                	push   r15
   c8c83:	41 56                	push   r14
   c8c85:	41 55                	push   r13
   c8c87:	41 54                	push   r12
   c8c89:	53                   	push   rbx
   c8c8a:	48 83 ec 18          	sub    rsp,0x18
   c8c8e:	48 01 d2             	add    rdx,rdx
   c8c91:	48 8d 04 09          	lea    rax,[rcx+rcx*1]
   c8c95:	4d 01 c1             	add    r9,r8
   c8c98:	66 66 66 66 66 66 2e 	data16 data16 data16 data16 data16 cs nop WORD PTR [rax+rax*1+0x0]
   c8c9f:	0f 1f 84 00 00 00 00 
   c8ca6:	00 
   c8ca7:	66 66 66 66 66 66 2e 	data16 data16 data16 data16 data16 cs nop WORD PTR [rax+rax*1+0x0]
   c8cae:	0f 1f 84 00 00 00 00 
   c8cb5:	00 
   c8cb6:	66 2e 0f 1f 84 00 00 	cs nop WORD PTR [rax+rax*1+0x0]
   c8cbd:	00 00 00 
   c8cc0:	48 39 c2             	cmp    rdx,rax
   c8cc3:	0f 83 bc 01 00 00    	jae    c8e85 <_RNvNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour22spell_inline_long_avx2+0x205>
   c8cc9:	48 8b 6c 24 58       	mov    rbp,QWORD PTR [rsp+0x58]
   c8cce:	48 8b 5c 24 50       	mov    rbx,QWORD PTR [rsp+0x50]
   c8cd3:	4c 8d 3c 4e          	lea    r15,[rsi+rcx*2]
   c8cd7:	48 01 f2             	add    rdx,rsi
   c8cda:	eb 23                	jmp    c8cff <_RNvNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour22spell_inline_long_avx2+0x7f>
   c8cdc:	0f 1f 40 00          	nop    DWORD PTR [rax+0x0]
   c8ce0:	41 c1 e3 04          	shl    r11d,0x4
   c8ce4:	c4 a1 78 10 04 1b    	vmovups xmm0,XMMWORD PTR [rbx+r11*1]
   c8cea:	c4 c1 78 11 01       	vmovups XMMWORD PTR [r9],xmm0
   c8cef:	49 01 c1             	add    r9,rax
   c8cf2:	48 83 c2 02          	add    rdx,0x2
   c8cf6:	4c 39 fa             	cmp    rdx,r15
   c8cf9:	0f 83 86 01 00 00    	jae    c8e85 <_RNvNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour22spell_inline_long_avx2+0x205>
   c8cff:	44 0f b7 1a          	movzx  r11d,WORD PTR [rdx]
   c8d03:	42 0f b6 44 1d 00    	movzx  eax,BYTE PTR [rbp+r11*1+0x0]
   c8d09:	48 3d ff 00 00 00    	cmp    rax,0xff
   c8d0f:	75 cf                	jne    c8ce0 <_RNvNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour22spell_inline_long_avx2+0x60>
   c8d11:	44 89 d8             	mov    eax,r11d
   c8d14:	c1 e0 04             	shl    eax,0x4
   c8d17:	44 8b 14 03          	mov    r10d,DWORD PTR [rbx+rax*1]
   c8d1b:	8b 44 03 04          	mov    eax,DWORD PTR [rbx+rax*1+0x4]
   c8d1f:	48 39 44 24 68       	cmp    QWORD PTR [rsp+0x68],rax
   c8d24:	0f 92 c3             	setb   bl
   c8d27:	44 39 d0             	cmp    eax,r10d
   c8d2a:	0f 82 0b 01 00 00    	jb     c8e3b <_RNvNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour22spell_inline_long_avx2+0x1bb>
   c8d30:	84 db                	test   bl,bl
   c8d32:	0f 85 87 01 00 00    	jne    c8ebf <_RNvNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour22spell_inline_long_avx2+0x23f>
   c8d38:	49 89 d4             	mov    r12,rdx
   c8d3b:	49 29 f4             	sub    r12,rsi
   c8d3e:	49 d1 ec             	shr    r12,1
   c8d41:	4c 89 cb             	mov    rbx,r9
   c8d44:	4c 29 c3             	sub    rbx,r8
   c8d47:	4c 29 d0             	sub    rax,r10
   c8d4a:	4c 8d 34 18          	lea    r14,[rax+rbx*1]
   c8d4e:	4c 3b 74 24 70       	cmp    r14,QWORD PTR [rsp+0x70]
   c8d53:	0f 87 3b 01 00 00    	ja     c8e94 <_RNvNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour22spell_inline_long_avx2+0x214>
   c8d59:	4d 89 fd             	mov    r13,r15
   c8d5c:	4d 89 e7             	mov    r15,r12
   c8d5f:	49 f7 d7             	not    r15
   c8d62:	49 01 cf             	add    r15,rcx
   c8d65:	49 c1 e7 04          	shl    r15,0x4
   c8d69:	4d 01 f7             	add    r15,r14
   c8d6c:	4c 3b 7c 24 78       	cmp    r15,QWORD PTR [rsp+0x78]
   c8d71:	0f 87 1d 01 00 00    	ja     c8e94 <_RNvNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour22spell_inline_long_avx2+0x214>
   c8d77:	4d 89 ef             	mov    r15,r13
   c8d7a:	4c 03 54 24 60       	add    r10,QWORD PTR [rsp+0x60]
   c8d7f:	83 f8 41             	cmp    eax,0x41
   c8d82:	73 4f                	jae    c8dd3 <_RNvNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour22spell_inline_long_avx2+0x153>
   c8d84:	83 f8 0f             	cmp    eax,0xf
   c8d87:	0f 86 ba 00 00 00    	jbe    c8e47 <_RNvNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour22spell_inline_long_avx2+0x1c7>
   c8d8d:	4c 8d 58 f0          	lea    r11,[rax-0x10]
   c8d91:	49 83 fb 10          	cmp    r11,0x10
   c8d95:	bb 10 00 00 00       	mov    ebx,0x10
   c8d9a:	49 0f 42 db          	cmovb  rbx,r11
   c8d9e:	49 29 db             	sub    r11,rbx
   c8da1:	c4 c1 78 10 02       	vmovups xmm0,XMMWORD PTR [r10]
   c8da6:	c4 c1 78 10 0c 1a    	vmovups xmm1,XMMWORD PTR [r10+rbx*1]
   c8dac:	c4 81 78 10 14 1a    	vmovups xmm2,XMMWORD PTR [r10+r11*1]
   c8db2:	c4 c1 78 10 5c 02 f0 	vmovups xmm3,XMMWORD PTR [r10+rax*1-0x10]
   c8db9:	c4 c1 78 11 01       	vmovups XMMWORD PTR [r9],xmm0
   c8dbe:	c4 c1 78 11 0c 19    	vmovups XMMWORD PTR [r9+rbx*1],xmm1
   c8dc4:	c4 81 78 11 14 19    	vmovups XMMWORD PTR [r9+r11*1],xmm2
   c8dca:	c4 c1 78 11 5c 01 f0 	vmovups XMMWORD PTR [r9+rax*1-0x10],xmm3
   c8dd1:	eb 4e                	jmp    c8e21 <_RNvNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour22spell_inline_long_avx2+0x1a1>
   c8dd3:	41 bb 40 00 00 00    	mov    r11d,0x40
   c8dd9:	0f 1f 80 00 00 00 00 	nop    DWORD PTR [rax+0x0]
   c8de0:	c4 81 7c 10 44 1a c0 	vmovups ymm0,YMMWORD PTR [r10+r11*1-0x40]
   c8de7:	c4 81 7c 10 4c 1a e0 	vmovups ymm1,YMMWORD PTR [r10+r11*1-0x20]
   c8dee:	c4 81 7c 11 44 19 c0 	vmovups YMMWORD PTR [r9+r11*1-0x40],ymm0
   c8df5:	c4 81 7c 11 4c 19 e0 	vmovups YMMWORD PTR [r9+r11*1-0x20],ymm1
   c8dfc:	49 83 c3 40          	add    r11,0x40
   c8e00:	49 39 c3             	cmp    r11,rax
   c8e03:	76 db                	jbe    c8de0 <_RNvNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour22spell_inline_long_avx2+0x160>
   c8e05:	c4 c1 7c 10 44 02 c0 	vmovups ymm0,YMMWORD PTR [r10+rax*1-0x40]
   c8e0c:	c4 c1 7c 10 4c 02 e0 	vmovups ymm1,YMMWORD PTR [r10+rax*1-0x20]
   c8e13:	c4 c1 7c 11 44 01 c0 	vmovups YMMWORD PTR [r9+rax*1-0x40],ymm0
   c8e1a:	c4 c1 7c 11 4c 01 e0 	vmovups YMMWORD PTR [r9+rax*1-0x20],ymm1
   c8e21:	4d 01 c6             	add    r14,r8
   c8e24:	4d 89 f1             	mov    r9,r14
   c8e27:	48 8b 5c 24 50       	mov    rbx,QWORD PTR [rsp+0x50]
   c8e2c:	48 83 c2 02          	add    rdx,0x2
   c8e30:	4c 39 fa             	cmp    rdx,r15
   c8e33:	0f 82 c6 fe ff ff    	jb     c8cff <_RNvNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour22spell_inline_long_avx2+0x7f>
   c8e39:	eb 4a                	jmp    c8e85 <_RNvNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour22spell_inline_long_avx2+0x205>
   c8e3b:	b3 01                	mov    bl,0x1
   c8e3d:	84 db                	test   bl,bl
   c8e3f:	0f 84 f3 fe ff ff    	je     c8d38 <_RNvNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour22spell_inline_long_avx2+0xb8>
   c8e45:	eb 78                	jmp    c8ebf <_RNvNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour22spell_inline_long_avx2+0x23f>
   c8e47:	48 89 7c 24 10       	mov    QWORD PTR [rsp+0x10],rdi
   c8e4c:	4c 89 cf             	mov    rdi,r9
   c8e4f:	48 89 74 24 08       	mov    QWORD PTR [rsp+0x8],rsi
   c8e54:	4c 89 d6             	mov    rsi,r10
   c8e57:	48 89 14 24          	mov    QWORD PTR [rsp],rdx
   c8e5b:	48 89 c2             	mov    rdx,rax
   c8e5e:	4d 89 c7             	mov    r15,r8
   c8e61:	48 89 cb             	mov    rbx,rcx
   c8e64:	c5 f8 77             	vzeroupper
   c8e67:	e8 fc fd ff ff       	call   c8c68 <_RNvNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour20copy_long_small_cold>
   c8e6c:	48 8b 74 24 08       	mov    rsi,QWORD PTR [rsp+0x8]
   c8e71:	48 8b 14 24          	mov    rdx,QWORD PTR [rsp]
   c8e75:	48 89 d9             	mov    rcx,rbx
   c8e78:	4d 89 f8             	mov    r8,r15
   c8e7b:	4d 89 ef             	mov    r15,r13
   c8e7e:	48 8b 7c 24 10       	mov    rdi,QWORD PTR [rsp+0x10]
   c8e83:	eb 9c                	jmp    c8e21 <_RNvNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour22spell_inline_long_avx2+0x1a1>
   c8e85:	4d 29 c1             	sub    r9,r8
   c8e88:	b9 08 00 00 00       	mov    ecx,0x8
   c8e8d:	31 c0                	xor    eax,eax
   c8e8f:	4c 89 cb             	mov    rbx,r9
   c8e92:	eb 12                	jmp    c8ea6 <_RNvNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour22spell_inline_long_avx2+0x226>
   c8e94:	4c 89 67 08          	mov    QWORD PTR [rdi+0x8],r12
   c8e98:	4c 89 5f 10          	mov    QWORD PTR [rdi+0x10],r11
   c8e9c:	b8 01 00 00 00       	mov    eax,0x1
   c8ea1:	b9 18 00 00 00       	mov    ecx,0x18
   c8ea6:	48 89 1c 0f          	mov    QWORD PTR [rdi+rcx*1],rbx
   c8eaa:	48 89 07             	mov    QWORD PTR [rdi],rax
   c8ead:	48 83 c4 18          	add    rsp,0x18
   c8eb1:	5b                   	pop    rbx
   c8eb2:	41 5c                	pop    r12
   c8eb4:	41 5d                	pop    r13
   c8eb6:	41 5e                	pop    r14
   c8eb8:	41 5f                	pop    r15
   c8eba:	5d                   	pop    rbp
   c8ebb:	c5 f8 77             	vzeroupper
   c8ebe:	c3                   	ret
   c8ebf:	48 8d 0d da de 04 00 	lea    rcx,[rip+0x4deda]        # 116da0 <__frame_dummy_init_array_entry+0x3250>
   c8ec6:	4c 89 d7             	mov    rdi,r10
   c8ec9:	48 89 c6             	mov    rsi,rax
   c8ecc:	48 8b 54 24 68       	mov    rdx,QWORD PTR [rsp+0x68]
   c8ed1:	c5 f8 77             	vzeroupper
   c8ed4:	e8 d7 d8 00 00       	call   d67b0 <_RNvNtNtCskADBYZwJmSU_4core5slice5index16slice_index_fail>
   c8ed9:	cc                   	int3
   c8eda:	cc                   	int3
   c8edb:	cc                   	int3
   c8edc:	cc                   	int3
   c8edd:	cc                   	int3
   c8ede:	cc                   	int3
   c8edf:	cc                   	int3

00000000000c8ee0 <_RNvNtNtCseFLKX8ywe7D_5mibz24open13out_tail_tour24spell_evac_u16_no_settle>:
   c8ee0:	55                   	push   rbp
   c8ee1:	41 57                	push   r15
   c8ee3:	41 56                	push   r14
   c8ee5:	41 55                	push   r13
   c8ee7:	41 54                	push   r12
   c8ee9:	53                   	push   rbx
   c8eea:	48 83 ec 58          	sub    rsp,0x58
   c8eee:	4c 89 4c 24 18       	mov    QWORD PTR [rsp+0x18],r9
   c8ef3:	4c 89 44 24 10       	mov    QWORD PTR [rsp+0x10],r8
   c8ef8:	49 89 ce             	mov    r14,rcx
   c8efb:	48 89 d3             	mov    rbx,rdx
   c8efe:	49                   	rex.WB
   c8eff:	89                   	.byte 0x89
