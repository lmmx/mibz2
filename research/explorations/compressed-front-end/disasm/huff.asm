
target/release/examples/ab:     file format elf64-x86-64


Disassembly of section .text:

0000000000156c00 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_>:
156c00:	push   rbp
156c01:	push   r15
156c03:	push   r14
156c05:	push   r13
156c07:	push   r12
156c09:	push   rbx
156c0a:	sub    rsp,0x108
156c11:	mov    QWORD PTR [rsp+0x80],r8
156c19:	mov    QWORD PTR [rsp+0xd8],rdi
156c21:	mov    rax,QWORD PTR [rsp+0x150]
156c29:	mov    QWORD PTR [rax],0x0
156c30:	test   rcx,rcx
156c33:	je     15a332 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x3732>
156c39:	mov    r8,rax
156c3c:	mov    r10,QWORD PTR [rsp+0x148]
156c44:	mov    r11,QWORD PTR [rsp+0x140]
156c4c:	lea    rax,[rdx+rcx*4]
156c50:	mov    QWORD PTR [rsp+0xe8],rax
156c58:	lea    rax,[r11*8+0x0]
156c60:	mov    QWORD PTR [rsp+0xe0],rax
156c68:	mov    QWORD PTR [rsp+0x88],0x0
156c74:	mov    DWORD PTR [rsp+0x3c],eax
156c78:	mov    QWORD PTR [rsp+0x30],r9
156c7d:	mov    QWORD PTR [rsp+0xf0],rsi
156c85:	movzx  edi,BYTE PTR [rdx]
156c88:	cmp    rdi,0x6
156c8c:	jae    15a4ea <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x38ea>
156c92:	mov    QWORD PTR [rsp+0xf8],rdx
156c9a:	movzx  ebx,WORD PTR [rdx+0x2]
156c9e:	test   rbx,rbx
156ca1:	je     15a310 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x3710>
156ca7:	imul   rax,rdi,0x1bc8
156cae:	add    rax,rsi
156cb1:	mov    QWORD PTR [rsp+0x40],rax
156cb6:	mov    rax,QWORD PTR [rsp+0x80]
156cbe:	mov    rsi,QWORD PTR [rax]
156cc1:	imul   rax,rbx,0x7d
156cc5:	add    rax,0x10
156cc9:	add    rax,rsi
156ccc:	mov    rcx,0xffffffffffffffff
156cd3:	cmovb  rax,rcx
156cd7:	mov    r14,rbx
156cda:	cmp    rax,r11
156cdd:	mov    QWORD PTR [rsp+0x100],rbx
156ce5:	jbe    1574cf <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x8cf>
156ceb:	mov    rax,rsi
156cee:	add    rax,0x10
156cf2:	cmovb  rax,rcx
156cf6:	mov    rcx,r11
156cf9:	sub    rcx,rax
156cfc:	mov    r14d,0x0
156d02:	cmovae r14,rcx
156d06:	cmp    r14,0x7c
156d0a:	ja     1574b0 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x8b0>
156d10:	mov    rdx,QWORD PTR [rsp+0x80]
156d18:	mov    rcx,QWORD PTR [rdx+0x8]
156d1c:	mov    eax,DWORD PTR [rdx+0x10]
156d1f:	mov    edi,DWORD PTR [rdx+0x14]
156d22:	mov    rdx,QWORD PTR [rsp+0x40]
156d27:	movzx  edx,WORD PTR [rdx+0x1bc4]
156d2e:	mov    WORD PTR [rsp+0x90],dx
156d36:	cmp    rsi,0xfffffffffffffff7
156d3a:	ja     158874 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x1c74>
156d40:	lea    rdx,[rsi+0x8]
156d44:	cmp    rdx,r11
156d47:	ja     158874 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x1c74>
156d4d:	mov    DWORD PTR [rsp+0xc],edi
156d51:	mov    rdx,QWORD PTR [r9+rsi*1]
156d55:	bswap  rdx
156d58:	shrx   r15,rdx,rax
156d5d:	or     r15,rcx
156d60:	mov    ebx,0x3f
156d65:	sub    ebx,eax
156d67:	mov    ecx,ebx
156d69:	shr    ecx,0x3
156d6c:	add    rsi,rcx
156d6f:	and    ebx,0xfffffff8
156d72:	add    ebx,eax
156d74:	mov    rdi,r8
156d77:	mov    r8,QWORD PTR [rsp+0x40]
156d7c:	cmp    BYTE PTR [r8+0x1bc6],0x0
156d84:	je     1588e1 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x1ce1>
156d8a:	mov    r12d,0x32
156d90:	mov    rcx,QWORD PTR [rsp+0x88]
156d98:	jmp    156dfd <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x1fd>
156d9a:	nop    WORD PTR [rax+rax*1+0x0]
156da0:	mov    r14,rsi
156da3:	mov    rsi,r10
156da6:	mov    rdx,r13
156da9:	mov    rcx,QWORD PTR [rsp+0x158]
156db1:	call   156760 <_RINvMs_NtCsfRra0z5hKeI_5mibz24huffNtB5_7Patches5flushNtNtB7_5block6SymBufEB7_>
156db6:	mov    rsi,r14
156db9:	mov    r8,QWORD PTR [rsp+0x40]
156dbe:	mov    r11,QWORD PTR [rsp+0x140]
156dc6:	mov    r10,QWORD PTR [rsp+0x148]
156dce:	mov    rdi,QWORD PTR [rsp+0x150]
156dd6:	mov    r9,QWORD PTR [rsp+0x30]
156ddb:	xor    edx,edx
156ddd:	mov    r12,QWORD PTR [rsp+0xc8]
156de5:	add    r12,QWORD PTR [rsp+0xc0]
156ded:	sub    r12,r13
156df0:	mov    rcx,rdx
156df3:	cmp    r12,0xb
156df7:	jbe    15915b <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x255b>
156dfd:	mov    QWORD PTR [rsp+0xc8],r12
156e05:	lea    rdx,[rcx+r12*1]
156e09:	add    rdx,0xfffffffffffffff4
156e0d:	cmp    rdx,0x3e8
156e14:	mov    eax,0x3e8
156e19:	cmovae rdx,rax
156e1d:	mov    r13,rcx
156e20:	mov    QWORD PTR [rsp+0xc0],rcx
156e28:	mov    QWORD PTR [rsp+0xd0],rdx
156e30:	cmp    rcx,rdx
156e33:	jbe    156e60 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x260>
156e35:	mov    rdx,r13
156e38:	cmp    r13,0x3e8
156e3f:	jbe    156ddd <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x1dd>
156e41:	cmp    r13,0x413
156e48:	jb     156da0 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x1a0>
156e4e:	jmp    15a41e <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x381e>
156e53:	data16 data16 data16 cs nop WORD PTR [rax+rax*1+0x0]
156e60:	mov    rcx,rsi
156e63:	lea    rsi,[r13+0x14]
156e67:	cmp    rsi,0x413
156e6e:	jae    15a398 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x3798>
156e74:	lea    rbp,[r10+r13*1]
156e78:	mov    rax,r15
156e7b:	shr    rax,0x36
156e7f:	mov    edx,DWORD PTR [r8+rax*4]
156e83:	mov    r14d,edx
156e86:	shr    r14d,0x1e
156e8a:	je     157043 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x443>
156e90:	shlx   r15,r15,rdx
156e95:	mov    eax,edx
156e97:	and    eax,0xf
156e9a:	sub    ebx,eax
156e9c:	shr    edx,0x6
156e9f:	mov    DWORD PTR [rbp+0x0],edx
156ea2:	mov    rsi,rcx
156ea5:	mov    rax,r15
156ea8:	shr    rax,0x36
156eac:	mov    edx,DWORD PTR [r8+rax*4]
156eb0:	mov    eax,edx
156eb2:	shr    eax,0x1e
156eb5:	je     157082 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x482>
156ebb:	shlx   r15,r15,rdx
156ec0:	mov    ecx,edx
156ec2:	and    ecx,0xf
156ec5:	sub    ebx,ecx
156ec7:	shr    edx,0x6
156eca:	mov    DWORD PTR [rbp+r14*1+0x0],edx
156ecf:	add    r14,rax
156ed2:	mov    rax,r15
156ed5:	shr    rax,0x36
156ed9:	mov    edx,DWORD PTR [r8+rax*4]
156edd:	mov    r12d,edx
156ee0:	shr    r12d,0x1e
156ee4:	mov    QWORD PTR [rsp+0x98],rbp
156eec:	je     1570c2 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x4c2>
156ef2:	shlx   r15,r15,rdx
156ef7:	mov    eax,edx
156ef9:	and    eax,0xf
156efc:	sub    ebx,eax
156efe:	shr    edx,0x6
156f01:	mov    DWORD PTR [rbp+r14*1+0x0],edx
156f06:	mov    rax,r15
156f09:	shr    rax,0x36
156f0d:	mov    ebp,DWORD PTR [r8+rax*4]
156f11:	cmp    rsi,0xfffffffffffffff7
156f15:	ja     156f8a <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x38a>
156f17:	lea    rax,[rsi+0x8]
156f1b:	cmp    rax,r11
156f1e:	ja     156f8a <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x38a>
156f20:	mov    rax,QWORD PTR [r9+rsi*1]
156f24:	bswap  rax
156f27:	shrx   rax,rax,rbx
156f2c:	or     rax,r15
156f2f:	mov    ecx,0x3f
156f34:	sub    ecx,ebx
156f36:	mov    edx,ecx
156f38:	shr    edx,0x3
156f3b:	add    rsi,rdx
156f3e:	and    ecx,0xfffffff8
156f41:	add    ecx,ebx
156f43:	mov    ebx,ecx
156f45:	add    r14,r12
156f48:	mov    ecx,ebp
156f4a:	shr    ecx,0x1e
156f4d:	je     156ffb <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x3fb>
156f53:	shlx   r15,rax,rbp
156f58:	mov    eax,ebp
156f5a:	and    eax,0xf
156f5d:	sub    ebx,eax
156f5f:	shr    ebp,0x6
156f62:	mov    rax,QWORD PTR [rsp+0x98]
156f6a:	mov    DWORD PTR [rax+r14*1],ebp
156f6e:	add    r14,r13
156f71:	add    r14,rcx
156f74:	mov    r13,r14
156f77:	cmp    r14,QWORD PTR [rsp+0xd0]
156f7f:	jbe    156e60 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x260>
156f85:	jmp    156e35 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x235>
156f8a:	mov    QWORD PTR [rsp+0x48],rsi
156f8f:	mov    QWORD PTR [rsp+0x50],r15
156f94:	mov    DWORD PTR [rsp+0x58],ebx
156f98:	mov    eax,DWORD PTR [rsp+0xc]
156f9c:	mov    DWORD PTR [rsp+0x5c],eax
156fa0:	lea    rdi,[rsp+0x10]
156fa5:	lea    rsi,[rsp+0x48]
156faa:	mov    rdx,r9
156fad:	mov    rcx,r11
156fb0:	call   14fc70 <_RNvMNtCsfRra0z5hKeI_5mibz24bitsNtB2_3Reg11refill_slow>
156fb5:	mov    r8,QWORD PTR [rsp+0x40]
156fba:	mov    r11,QWORD PTR [rsp+0x140]
156fc2:	mov    r10,QWORD PTR [rsp+0x148]
156fca:	mov    rdi,QWORD PTR [rsp+0x150]
156fd2:	mov    r9,QWORD PTR [rsp+0x30]
156fd7:	mov    rsi,QWORD PTR [rsp+0x10]
156fdc:	mov    rax,QWORD PTR [rsp+0x18]
156fe1:	mov    ebx,DWORD PTR [rsp+0x20]
156fe5:	mov    ecx,DWORD PTR [rsp+0x24]
156fe9:	mov    DWORD PTR [rsp+0xc],ecx
156fed:	add    r14,r12
156ff0:	mov    ecx,ebp
156ff2:	shr    ecx,0x1e
156ff5:	jne    156f53 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x353>
156ffb:	test   ebp,0x4000000
157001:	je     1573b7 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x7b7>
157007:	mov    rcx,QWORD PTR [rdi]
15700a:	cmp    rcx,0x412
157011:	jae    157022 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x422>
157013:	lea    edx,[r14+r13*1]
157017:	mov    WORD PTR [rdi+rcx*2+0x8],dx
15701c:	inc    rcx
15701f:	mov    QWORD PTR [rdi],rcx
157022:	and    ebp,0x3f
157025:	shlx   r15,rax,rbp
15702a:	sub    ebx,ebp
15702c:	mov    rax,QWORD PTR [rsp+0x98]
157034:	mov    BYTE PTR [rax+r14*1],0x0
157039:	mov    ecx,0x1
15703e:	jmp    156f6e <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x36e>
157043:	test   edx,0x4000000
157049:	je     157103 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x503>
15704f:	mov    rax,QWORD PTR [rdi]
157052:	cmp    rax,0x412
157058:	mov    rsi,rcx
15705b:	jae    157069 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x469>
15705d:	mov    WORD PTR [rdi+rax*2+0x8],r13w
157063:	inc    rax
157066:	mov    QWORD PTR [rdi],rax
157069:	and    edx,0x3f
15706c:	shlx   r15,r15,rdx
157071:	sub    ebx,edx
157073:	mov    BYTE PTR [rbp+0x0],0x0
157077:	mov    r14d,0x1
15707d:	jmp    156ea5 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x2a5>
157082:	test   edx,0x4000000
157088:	je     1571e3 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x5e3>
15708e:	mov    rax,QWORD PTR [rdi]
157091:	cmp    rax,0x412
157097:	jae    1570a8 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x4a8>
157099:	lea    ecx,[r14+r13*1]
15709d:	mov    WORD PTR [rdi+rax*2+0x8],cx
1570a2:	inc    rax
1570a5:	mov    QWORD PTR [rdi],rax
1570a8:	and    edx,0x3f
1570ab:	shlx   r15,r15,rdx
1570b0:	sub    ebx,edx
1570b2:	mov    BYTE PTR [rbp+r14*1+0x0],0x0
1570b8:	mov    eax,0x1
1570bd:	jmp    156ecf <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x2cf>
1570c2:	test   edx,0x4000000
1570c8:	je     1572c9 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x6c9>
1570ce:	mov    rax,QWORD PTR [rdi]
1570d1:	cmp    rax,0x412
1570d7:	jae    1570e8 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x4e8>
1570d9:	lea    ecx,[r14+r13*1]
1570dd:	mov    WORD PTR [rdi+rax*2+0x8],cx
1570e2:	inc    rax
1570e5:	mov    QWORD PTR [rdi],rax
1570e8:	and    edx,0x3f
1570eb:	shlx   r15,r15,rdx
1570f0:	sub    ebx,edx
1570f2:	mov    BYTE PTR [rbp+r14*1+0x0],0x0
1570f8:	mov    r12d,0x1
1570fe:	jmp    156f06 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x306>
157103:	mov    QWORD PTR [rsp+0x10],rcx
157108:	mov    QWORD PTR [rsp+0x18],r15
15710d:	mov    DWORD PTR [rsp+0x20],ebx
157111:	mov    eax,DWORD PTR [rsp+0xc]
157115:	mov    DWORD PTR [rsp+0x24],eax
157119:	lea    rdi,[rsp+0x48]
15711e:	mov    rsi,r8
157121:	lea    rcx,[rsp+0x10]
157126:	mov    r8,r9
157129:	mov    r9,r11
15712c:	call   156890 <_RNvMs2_NtCsfRra0z5hKeI_5mibz24huffNtB5_4Huff17decode_entry_slow>
157131:	mov    rax,QWORD PTR [rsp+0x48]
157136:	movzx  ecx,WORD PTR [rsp+0x50]
15713b:	lea    rdx,[rsp+0x52]
157140:	movups xmm0,XMMWORD PTR [rdx]
157143:	movaps XMMWORD PTR [rsp+0x10],xmm0
157148:	mov    rdx,QWORD PTR [rdx+0xe]
15714c:	mov    QWORD PTR [rsp+0x1e],rdx
157151:	mov    r12,QWORD PTR [rsp+0x68]
157156:	mov    r15,QWORD PTR [rsp+0x70]
15715b:	mov    ebx,DWORD PTR [rsp+0x78]
15715f:	mov    edx,DWORD PTR [rsp+0x7c]
157163:	mov    DWORD PTR [rsp+0xc],edx
157167:	cmp    rax,0xffffffffffffffff
15716b:	jne    159cad <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x30ad>
157171:	cmp    cx,WORD PTR [rsp+0x90]
157179:	je     15a2ec <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x36ec>
15717f:	movzx  eax,cx
157182:	cmp    eax,0xff
157187:	jbe    1571b0 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x5b0>
157189:	mov    rax,QWORD PTR [rsp+0x150]
157191:	mov    rax,QWORD PTR [rax]
157194:	cmp    rax,0x411
15719a:	ja     1571b0 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x5b0>
15719c:	mov    rdx,QWORD PTR [rsp+0x150]
1571a4:	mov    WORD PTR [rdx+rax*2+0x8],r13w
1571aa:	inc    rax
1571ad:	mov    QWORD PTR [rdx],rax
1571b0:	mov    BYTE PTR [rbp+0x0],cl
1571b3:	mov    r14d,0x1
1571b9:	mov    r9,QWORD PTR [rsp+0x30]
1571be:	mov    rdi,QWORD PTR [rsp+0x150]
1571c6:	mov    r10,QWORD PTR [rsp+0x148]
1571ce:	mov    r11,QWORD PTR [rsp+0x140]
1571d6:	mov    r8,QWORD PTR [rsp+0x40]
1571db:	mov    rsi,r12
1571de:	jmp    156ea5 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x2a5>
1571e3:	mov    QWORD PTR [rsp+0x10],rsi
1571e8:	mov    QWORD PTR [rsp+0x18],r15
1571ed:	mov    DWORD PTR [rsp+0x20],ebx
1571f1:	mov    eax,DWORD PTR [rsp+0xc]
1571f5:	mov    DWORD PTR [rsp+0x24],eax
1571f9:	lea    rdi,[rsp+0x48]
1571fe:	mov    rsi,r8
157201:	lea    rcx,[rsp+0x10]
157206:	mov    r8,r9
157209:	mov    r9,r11
15720c:	call   156890 <_RNvMs2_NtCsfRra0z5hKeI_5mibz24huffNtB5_4Huff17decode_entry_slow>
157211:	mov    rax,QWORD PTR [rsp+0x48]
157216:	movzx  ecx,WORD PTR [rsp+0x50]
15721b:	lea    rdx,[rsp+0x52]
157220:	movups xmm0,XMMWORD PTR [rdx]
157223:	movaps XMMWORD PTR [rsp+0x10],xmm0
157228:	mov    rdx,QWORD PTR [rdx+0xe]
15722c:	mov    QWORD PTR [rsp+0x1e],rdx
157231:	mov    r12,QWORD PTR [rsp+0x68]
157236:	mov    r15,QWORD PTR [rsp+0x70]
15723b:	mov    ebx,DWORD PTR [rsp+0x78]
15723f:	mov    edx,DWORD PTR [rsp+0x7c]
157243:	mov    DWORD PTR [rsp+0xc],edx
157247:	cmp    rax,0xffffffffffffffff
15724b:	jne    159cad <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x30ad>
157251:	lea    rax,[r14+r13*1]
157255:	cmp    cx,WORD PTR [rsp+0x90]
15725d:	je     15a2bb <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x36bb>
157263:	movzx  edx,cx
157266:	cmp    edx,0xff
15726c:	jbe    157295 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x695>
15726e:	mov    rdx,QWORD PTR [rsp+0x150]
157276:	mov    rdx,QWORD PTR [rdx]
157279:	cmp    rdx,0x411
157280:	ja     157295 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x695>
157282:	mov    rsi,QWORD PTR [rsp+0x150]
15728a:	mov    WORD PTR [rsi+rdx*2+0x8],ax
15728f:	inc    rdx
157292:	mov    QWORD PTR [rsi],rdx
157295:	mov    BYTE PTR [rbp+r14*1+0x0],cl
15729a:	mov    eax,0x1
15729f:	mov    r9,QWORD PTR [rsp+0x30]
1572a4:	mov    rdi,QWORD PTR [rsp+0x150]
1572ac:	mov    r10,QWORD PTR [rsp+0x148]
1572b4:	mov    r11,QWORD PTR [rsp+0x140]
1572bc:	mov    r8,QWORD PTR [rsp+0x40]
1572c1:	mov    rsi,r12
1572c4:	jmp    156ecf <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x2cf>
1572c9:	mov    QWORD PTR [rsp+0x10],rsi
1572ce:	mov    QWORD PTR [rsp+0x18],r15
1572d3:	mov    DWORD PTR [rsp+0x20],ebx
1572d7:	mov    eax,DWORD PTR [rsp+0xc]
1572db:	mov    DWORD PTR [rsp+0x24],eax
1572df:	lea    rdi,[rsp+0x48]
1572e4:	mov    rsi,r8
1572e7:	lea    rcx,[rsp+0x10]
1572ec:	mov    r8,r9
1572ef:	mov    r9,r11
1572f2:	call   156890 <_RNvMs2_NtCsfRra0z5hKeI_5mibz24huffNtB5_4Huff17decode_entry_slow>
1572f7:	mov    rax,QWORD PTR [rsp+0x48]
1572fc:	movzx  ecx,WORD PTR [rsp+0x50]
157301:	lea    rdx,[rsp+0x52]
157306:	movups xmm0,XMMWORD PTR [rdx]
157309:	movaps XMMWORD PTR [rsp+0x10],xmm0
15730e:	mov    rdx,QWORD PTR [rdx+0xe]
157312:	mov    QWORD PTR [rsp+0x1e],rdx
157317:	mov    rbp,QWORD PTR [rsp+0x68]
15731c:	mov    r15,QWORD PTR [rsp+0x70]
157321:	mov    ebx,DWORD PTR [rsp+0x78]
157325:	mov    edx,DWORD PTR [rsp+0x7c]
157329:	mov    DWORD PTR [rsp+0xc],edx
15732d:	cmp    rax,0xffffffffffffffff
157331:	jne    15a1bc <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x35bc>
157337:	lea    rax,[r14+r13*1]
15733b:	cmp    cx,WORD PTR [rsp+0x90]
157343:	je     15a25a <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x365a>
157349:	movzx  edx,cx
15734c:	cmp    edx,0xff
157352:	jbe    15737b <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x77b>
157354:	mov    rdx,QWORD PTR [rsp+0x150]
15735c:	mov    rdx,QWORD PTR [rdx]
15735f:	cmp    rdx,0x411
157366:	ja     15737b <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x77b>
157368:	mov    rsi,QWORD PTR [rsp+0x150]
157370:	mov    WORD PTR [rsi+rdx*2+0x8],ax
157375:	inc    rdx
157378:	mov    QWORD PTR [rsi],rdx
15737b:	mov    rax,QWORD PTR [rsp+0x98]
157383:	mov    BYTE PTR [rax+r14*1],cl
157387:	mov    r12d,0x1
15738d:	mov    r9,QWORD PTR [rsp+0x30]
157392:	mov    rdi,QWORD PTR [rsp+0x150]
15739a:	mov    r10,QWORD PTR [rsp+0x148]
1573a2:	mov    r11,QWORD PTR [rsp+0x140]
1573aa:	mov    r8,QWORD PTR [rsp+0x40]
1573af:	mov    rsi,rbp
1573b2:	jmp    156f06 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x306>
1573b7:	mov    QWORD PTR [rsp+0x10],rsi
1573bc:	mov    QWORD PTR [rsp+0x18],rax
1573c1:	mov    DWORD PTR [rsp+0x20],ebx
1573c5:	mov    eax,DWORD PTR [rsp+0xc]
1573c9:	mov    DWORD PTR [rsp+0x24],eax
1573cd:	lea    rdi,[rsp+0x48]
1573d2:	mov    rsi,r8
1573d5:	mov    edx,ebp
1573d7:	lea    rcx,[rsp+0x10]
1573dc:	mov    r8,r9
1573df:	mov    r9,r11
1573e2:	call   156890 <_RNvMs2_NtCsfRra0z5hKeI_5mibz24huffNtB5_4Huff17decode_entry_slow>
1573e7:	mov    rax,QWORD PTR [rsp+0x48]
1573ec:	movzx  ecx,WORD PTR [rsp+0x50]
1573f1:	lea    rdx,[rsp+0x52]
1573f6:	movups xmm0,XMMWORD PTR [rdx]
1573f9:	movaps XMMWORD PTR [rsp+0x10],xmm0
1573fe:	mov    rdx,QWORD PTR [rdx+0xe]
157402:	mov    QWORD PTR [rsp+0x1e],rdx
157407:	mov    r12,QWORD PTR [rsp+0x68]
15740c:	mov    r15,QWORD PTR [rsp+0x70]
157411:	mov    ebx,DWORD PTR [rsp+0x78]
157415:	mov    edx,DWORD PTR [rsp+0x7c]
157419:	mov    DWORD PTR [rsp+0xc],edx
15741d:	cmp    rax,0xffffffffffffffff
157421:	jne    159cad <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x30ad>
157427:	lea    rax,[r14+r13*1]
15742b:	cmp    cx,WORD PTR [rsp+0x90]
157433:	je     15a23c <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x363c>
157439:	movzx  edx,cx
15743c:	cmp    edx,0xff
157442:	jbe    15746b <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x86b>
157444:	mov    rdx,QWORD PTR [rsp+0x150]
15744c:	mov    rdx,QWORD PTR [rdx]
15744f:	cmp    rdx,0x411
157456:	ja     15746b <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x86b>
157458:	mov    rsi,QWORD PTR [rsp+0x150]
157460:	mov    WORD PTR [rsi+rdx*2+0x8],ax
157465:	inc    rdx
157468:	mov    QWORD PTR [rsi],rdx
15746b:	mov    rax,QWORD PTR [rsp+0x98]
157473:	mov    BYTE PTR [rax+r14*1],cl
157477:	mov    ecx,0x1
15747c:	mov    r9,QWORD PTR [rsp+0x30]
157481:	mov    rdi,QWORD PTR [rsp+0x150]
157489:	mov    r10,QWORD PTR [rsp+0x148]
157491:	mov    r11,QWORD PTR [rsp+0x140]
157499:	mov    r8,QWORD PTR [rsp+0x40]
15749e:	mov    rsi,r12
1574a1:	jmp    156f6e <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x36e>
1574a6:	cs nop WORD PTR [rax+rax*1+0x0]
1574b0:	mov    rdx,r14
1574b3:	movabs rax,0x624dd2f1a9fbe77
1574bd:	mulx   rax,rax,rax
1574c2:	sub    r14,rax
1574c5:	shr    r14,1
1574c8:	add    r14,rax
1574cb:	shr    r14,0x6
1574cf:	mov    rdx,QWORD PTR [rsp+0x80]
1574d7:	mov    rcx,QWORD PTR [rdx+0x8]
1574db:	mov    eax,DWORD PTR [rdx+0x10]
1574de:	mov    ebx,DWORD PTR [rdx+0x14]
1574e1:	mov    rdx,QWORD PTR [rsp+0x40]
1574e6:	movzx  edx,WORD PTR [rdx+0x1bc4]
1574ed:	mov    WORD PTR [rsp+0x3a],dx
1574f2:	cmp    rsi,0xfffffffffffffff7
1574f6:	ja     158815 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x1c15>
1574fc:	lea    rdx,[rsi+0x8]
157500:	cmp    rdx,r11
157503:	ja     158815 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x1c15>
157509:	mov    rdi,r8
15750c:	mov    DWORD PTR [rsp+0xc],ebx
157510:	mov    rdx,QWORD PTR [r9+rsi*1]
157514:	bswap  rdx
157517:	shrx   r15,rdx,rax
15751c:	or     r15,rcx
15751f:	mov    ebx,0x3f
157524:	sub    ebx,eax
157526:	mov    ecx,ebx
157528:	shr    ecx,0x3
15752b:	add    rsi,rcx
15752e:	and    ebx,0xfffffff8
157531:	add    ebx,eax
157533:	mov    QWORD PTR [rsp+0x90],r14
15753b:	imul   r13,r14,0x32
15753f:	mov    r8,QWORD PTR [rsp+0x40]
157544:	cmp    BYTE PTR [r8+0x1bc6],0x0
15754c:	je     157c90 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x1090>
157552:	mov    rax,QWORD PTR [rsp+0x88]
15755a:	mov    r14,rax
15755d:	mov    rcx,rax
157560:	cmp    r13,0xc
157564:	jae    157590 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x990>
157566:	jmp    157ca5 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x10a5>
15756b:	nop    DWORD PTR [rax+rax*1+0x0]
157570:	mov    r13,QWORD PTR [rsp+0xc8]
157578:	add    r13,QWORD PTR [rsp+0xc0]
157580:	sub    r13,r12
157583:	mov    rcx,r14
157586:	cmp    r13,0xb
15758a:	jbe    157ca5 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x10a5>
157590:	mov    QWORD PTR [rsp+0xc8],r13
157598:	lea    rdx,[rcx+r13*1]
15759c:	add    rdx,0xfffffffffffffff4
1575a0:	cmp    rdx,0x3e8
1575a7:	mov    eax,0x3e8
1575ac:	cmovae rdx,rax
1575b0:	mov    r12,rcx
1575b3:	mov    QWORD PTR [rsp+0xc0],rcx
1575bb:	mov    QWORD PTR [rsp+0xd0],rdx
1575c3:	cmp    rcx,rdx
1575c6:	jbe    157630 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0xa30>
1575c8:	mov    r14,r12
1575cb:	cmp    r12,0x3e8
1575d2:	jbe    157570 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x970>
1575d4:	cmp    r12,0x413
1575db:	jae    15a3f2 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x37f2>
1575e1:	mov    r14,rsi
1575e4:	mov    rsi,r10
1575e7:	mov    rdx,r12
1575ea:	mov    rcx,QWORD PTR [rsp+0x158]
1575f2:	call   156760 <_RINvMs_NtCsfRra0z5hKeI_5mibz24huffNtB5_7Patches5flushNtNtB7_5block6SymBufEB7_>
1575f7:	mov    rsi,r14
1575fa:	mov    r8,QWORD PTR [rsp+0x40]
1575ff:	mov    r11,QWORD PTR [rsp+0x140]
157607:	mov    r10,QWORD PTR [rsp+0x148]
15760f:	mov    rdi,QWORD PTR [rsp+0x150]
157617:	mov    r9,QWORD PTR [rsp+0x30]
15761c:	xor    r14d,r14d
15761f:	jmp    157570 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x970>
157624:	data16 data16 cs nop WORD PTR [rax+rax*1+0x0]
157630:	mov    rcx,rsi
157633:	lea    rsi,[r12+0x14]
157638:	cmp    rsi,0x413
15763f:	jae    15a370 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0x3770>
157645:	lea    r13,[r10+r12*1]
157649:	mov    rax,r15
15764c:	shr    rax,0x36
157650:	mov    edx,DWORD PTR [r8+rax*4]
157654:	mov    ebp,edx
157656:	shr    ebp,0x1e
157659:	je     157817 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0xc17>
15765f:	shlx   r14,r15,rdx
157664:	mov    eax,edx
157666:	and    eax,0xf
157669:	sub    ebx,eax
15766b:	shr    edx,0x6
15766e:	mov    DWORD PTR [r13+0x0],edx
157672:	mov    rsi,rcx
157675:	mov    rax,r14
157678:	shr    rax,0x36
15767c:	mov    edx,DWORD PTR [r8+rax*4]
157680:	mov    eax,edx
157682:	shr    eax,0x1e
157685:	mov    QWORD PTR [rsp+0x98],r12
15768d:	je     157856 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0xc56>
157693:	shlx   r14,r14,rdx
157698:	mov    ecx,edx
15769a:	and    ecx,0xf
15769d:	sub    ebx,ecx
15769f:	shr    edx,0x6
1576a2:	mov    r12,r13
1576a5:	mov    DWORD PTR [r13+rbp*1+0x0],edx
1576aa:	add    rbp,rax
1576ad:	mov    rax,r14
1576b0:	shr    rax,0x36
1576b4:	mov    edx,DWORD PTR [r8+rax*4]
1576b8:	mov    r13d,edx
1576bb:	shr    r13d,0x1e
1576bf:	je     157899 <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0xc99>
1576c5:	shlx   r15,r14,rdx
1576ca:	mov    eax,edx
1576cc:	and    eax,0xf
1576cf:	sub    ebx,eax
1576d1:	shr    edx,0x6
1576d4:	mov    DWORD PTR [r12+rbp*1],edx
1576d8:	mov    rax,r15
1576db:	shr    rax,0x36
1576df:	mov    r14d,DWORD PTR [r8+rax*4]
1576e3:	cmp    rsi,0xfffffffffffffff7
1576e7:	ja     15775c <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0xb5c>
1576e9:	lea    rax,[rsi+0x8]
1576ed:	cmp    rax,r11
1576f0:	ja     15775c <_RINvNtCsfRra0z5hKeI_5mibz25block16decode_runs_bmi2NtB2_6SymBufEB4_+0xb5c>
1576f2:	mov    rax,QWORD PTR [r9+rsi*1]
1576f6:	bswap  rax
1576f9:	shrx   rax,rax,rbx
1576fe:	rex.WR
1576ff:	.byte 0x9
