0000000000004500 <absolute>:
	89 f0                	mov    %esi,%eax
	89 d1                	mov    %edx,%ecx
	c1 e9 04             	shr    $0x4,%ecx
	74 2c                	je     4535 <absolute+0x35>
	0f 1f 80 00 00 00 00 	nopl   0x0(%rax)
	8b 00                	mov    (%rax),%eax
	8b 00                	mov    (%rax),%eax
	8b 00                	mov    (%rax),%eax
	8b 00                	mov    (%rax),%eax
	8b 00                	mov    (%rax),%eax
	8b 00                	mov    (%rax),%eax
	8b 00                	mov    (%rax),%eax
	8b 00                	mov    (%rax),%eax
	8b 00                	mov    (%rax),%eax
	8b 00                	mov    (%rax),%eax
	8b 00                	mov    (%rax),%eax
	8b 00                	mov    (%rax),%eax
	8b 00                	mov    (%rax),%eax
	8b 00                	mov    (%rax),%eax
	8b 00                	mov    (%rax),%eax
	8b 00                	mov    (%rax),%eax
	83 e9 01             	sub    $0x1,%ecx
	75 db                	jne    4510 <absolute+0x10>
	83 e2 0f             	and    $0xf,%edx
	74 07                	je     4541 <absolute+0x41>
	8b 00                	mov    (%rax),%eax
	83 ea 01             	sub    $0x1,%edx
	75 f9                	jne    453a <absolute+0x3a>
	c3                   	ret
0000000000004580 <indexed>:
	89 f0                	mov    %esi,%eax
	89 d1                	mov    %edx,%ecx
	c1 e9 04             	shr    $0x4,%ecx
	74 3c                	je     45c5 <indexed+0x45>
	0f 1f 80 00 00 00 00 	nopl   0x0(%rax)
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	83 e9 01             	sub    $0x1,%ecx
	75 cb                	jne    4590 <indexed+0x10>
	83 e2 0f             	and    $0xf,%edx
	74 08                	je     45d2 <indexed+0x52>
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	83 ea 01             	sub    $0x1,%edx
	75 f8                	jne    45ca <indexed+0x4a>
	c3                   	ret
0000000000004600 <indexed32>:
	89 f0                	mov    %esi,%eax
	89 d1                	mov    %edx,%ecx
	c1 e9 04             	shr    $0x4,%ecx
	74 4c                	je     4655 <indexed32+0x55>
	0f 1f 80 00 00 00 00 	nopl   0x0(%rax)
	67 8b 04 87          	mov    (%edi,%eax,4),%eax
	67 8b 04 87          	mov    (%edi,%eax,4),%eax
	67 8b 04 87          	mov    (%edi,%eax,4),%eax
	67 8b 04 87          	mov    (%edi,%eax,4),%eax
	67 8b 04 87          	mov    (%edi,%eax,4),%eax
	67 8b 04 87          	mov    (%edi,%eax,4),%eax
	67 8b 04 87          	mov    (%edi,%eax,4),%eax
	67 8b 04 87          	mov    (%edi,%eax,4),%eax
	67 8b 04 87          	mov    (%edi,%eax,4),%eax
	67 8b 04 87          	mov    (%edi,%eax,4),%eax
	67 8b 04 87          	mov    (%edi,%eax,4),%eax
	67 8b 04 87          	mov    (%edi,%eax,4),%eax
	67 8b 04 87          	mov    (%edi,%eax,4),%eax
	67 8b 04 87          	mov    (%edi,%eax,4),%eax
	67 8b 04 87          	mov    (%edi,%eax,4),%eax
	67 8b 04 87          	mov    (%edi,%eax,4),%eax
	83 e9 01             	sub    $0x1,%ecx
	75 bb                	jne    4610 <indexed32+0x10>
	83 e2 0f             	and    $0xf,%edx
	74 09                	je     4663 <indexed32+0x63>
	67 8b 04 87          	mov    (%edi,%eax,4),%eax
	83 ea 01             	sub    $0x1,%edx
	75 f7                	jne    465a <indexed32+0x5a>
	c3                   	ret
0000000000004680 <masked>:
	89 f0                	mov    %esi,%eax
	89 d1                	mov    %edx,%ecx
	c1 e9 04             	shr    $0x4,%ecx
	0f 84 8c 00 00 00    	je     4719 <masked+0x99>
	0f 1f 00             	nopl   (%rax)
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	25 ff ff 0f 00       	and    $0xfffff,%eax
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	25 ff ff 0f 00       	and    $0xfffff,%eax
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	25 ff ff 0f 00       	and    $0xfffff,%eax
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	25 ff ff 0f 00       	and    $0xfffff,%eax
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	25 ff ff 0f 00       	and    $0xfffff,%eax
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	25 ff ff 0f 00       	and    $0xfffff,%eax
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	25 ff ff 0f 00       	and    $0xfffff,%eax
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	25 ff ff 0f 00       	and    $0xfffff,%eax
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	25 ff ff 0f 00       	and    $0xfffff,%eax
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	25 ff ff 0f 00       	and    $0xfffff,%eax
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	25 ff ff 0f 00       	and    $0xfffff,%eax
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	25 ff ff 0f 00       	and    $0xfffff,%eax
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	25 ff ff 0f 00       	and    $0xfffff,%eax
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	25 ff ff 0f 00       	and    $0xfffff,%eax
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	25 ff ff 0f 00       	and    $0xfffff,%eax
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	25 ff ff 0f 00       	and    $0xfffff,%eax
	83 e9 01             	sub    $0x1,%ecx
	0f 85 77 ff ff ff    	jne    4690 <masked+0x10>
	83 e2 0f             	and    $0xf,%edx
	74 0d                	je     472b <masked+0xab>
	8b 04 87             	mov    (%rdi,%rax,4),%eax
	25 ff ff 0f 00       	and    $0xfffff,%eax
	83 ea 01             	sub    $0x1,%edx
	75 f3                	jne    471e <masked+0x9e>
	c3                   	ret
