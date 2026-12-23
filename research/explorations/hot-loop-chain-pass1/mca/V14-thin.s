	.intel_syntax noprefix
# V14 (chunk_p::<0, true, true>), thin path as compiled (default build)
	movzx	eax, word ptr [rsi]
	movzx	r12d, al
	mov	r13d, eax
	shr	r13d, 8
	add	rsi, 2
	cmp	r12w, 17
	jae	.Lthick
	mov	eax, dword ptr [r8 + 8*r13]
	lea	edi, [rax + 2*r12]
	cmp	edi, dword ptr [r8 + 8*r13 + 4]
	ja	.Lslow
	vmovd	xmm0, r9d
	vpbroadcastw	ymm0, xmm0
	vpaddw	ymm0, ymm0, ymm1
	vmovdqu	ymmword ptr [rcx + rax], ymm0
	mov	dword ptr [r8 + 8*r13], edi
	add	r12d, r9d
	mov	r9d, r12d
	cmp	rsi, rdx
	jb	.Ltop
.Lthick:
.Lslow:
.Ltop:
