# Verbatim A, process_chunk_slot8_avx2::<true, true>, thin path (w <= 16, slot fits), as compiled (identical in mibz2 a3dff72abe and the harness)
	.intel_syntax noprefix
	movzx	r10d, word ptr [rsi + 2*rcx]
	movzx	ebx, r10b
	mov	eax, r10d
	shr	eax, 8
	inc	rcx
	cmp	bx, 17
	jae	.Lthick
	mov	r10d, dword ptr [r14 + 8*rax]
	lea	r11d, [r10 + 2*rbx]
	cmp	r11d, dword ptr [r14 + 8*rax + 4]
	ja	.Lslow
	vmovd	xmm0, r15d
	vpbroadcastw	ymm0, xmm0
	vpaddw	ymm0, ymm0, ymm1
	vmovdqu	ymmword ptr [r13 + r10], ymm0
	mov	dword ptr [r14 + 8*rax], r11d
	add	r15d, ebx
	add	r12d, ebx
	cmp	rcx, r8
	jb	.Ltop
.Lthick:
.Lslow:
.Ltop:
