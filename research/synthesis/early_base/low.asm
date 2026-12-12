000000000000a7b0 <unsigned long early::run<early::Advance>(early::Advance, int)>:
    a7b0:	48 8b 54 24 08       	mov    0x8(%rsp),%rdx
    a7b5:	4c 8b 4c 24 10       	mov    0x10(%rsp),%r9
    a7ba:	89 f9                	mov    %edi,%ecx
    a7bc:	31 f6                	xor    %esi,%esi
    a7be:	4c 8b 44 24 18       	mov    0x18(%rsp),%r8
    a7c3:	48 8b 44 24 20       	mov    0x20(%rsp),%rax
    a7c8:	83 ff 07             	cmp    $0x7,%edi
    a7cb:	0f 8e 26 01 00 00    	jle    a8f7 <unsigned long early::run<early::Advance>(early::Advance, int)+0x147>
    a7d1:	66 66 2e 0f 1f 84 00 	data16 cs nopw 0x0(%rax,%rax,1)
    a7d8:	00 00 00 00
    a7dc:	0f 1f 40 00          	nopl   0x0(%rax)
    a7e0:	4c 8d 14 b6          	lea    (%rsi,%rsi,4),%r10
    a7e4:	41 8b 34 81          	mov    (%r9,%rax,4),%esi
    a7e8:	41 0f b7 04 81       	movzwl (%r9,%rax,4),%eax
    a7ed:	41 89 f1             	mov    %esi,%r9d
    a7f0:	c1 ee 12             	shr    $0x12,%esi
    a7f3:	4c 01 d6             	add    %r10,%rsi
    a7f6:	41 81 e1 00 00 03 00 	and    $0x30000,%r9d
    a7fd:	4c 8d 14 b6          	lea    (%rsi,%rsi,4),%r10
    a801:	4e 8d 0c 8a          	lea    (%rdx,%r9,4),%r9
    a805:	41 8b 34 80          	mov    (%r8,%rax,4),%esi
    a809:	41 0f b7 04 80       	movzwl (%r8,%rax,4),%eax
    a80e:	41 89 f0             	mov    %esi,%r8d
    a811:	c1 ee 12             	shr    $0x12,%esi
    a814:	4c 01 d6             	add    %r10,%rsi
    a817:	41 81 e0 00 00 03 00 	and    $0x30000,%r8d
    a81e:	4c 8d 14 b6          	lea    (%rsi,%rsi,4),%r10
    a822:	4e 8d 04 82          	lea    (%rdx,%r8,4),%r8
    a826:	41 8b 34 81          	mov    (%r9,%rax,4),%esi
    a82a:	41 0f b7 04 81       	movzwl (%r9,%rax,4),%eax
    a82f:	41 89 f1             	mov    %esi,%r9d
    a832:	c1 ee 12             	shr    $0x12,%esi
    a835:	4c 01 d6             	add    %r10,%rsi
    a838:	41 81 e1 00 00 03 00 	and    $0x30000,%r9d
    a83f:	4c 8d 14 b6          	lea    (%rsi,%rsi,4),%r10
