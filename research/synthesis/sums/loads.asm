0000000000404c40 <unsigned long sums::use<sums::Add<false> >(sums::Add<false>, int) [clone .isra.0]>:
  404c54:	0f b7 94 f7 08 a0 40 	movzwl 0x40a008(%rdi,%rsi,8),%edx
  404c5c:	0f b7 b4 f7 0a a0 40 	movzwl 0x40a00a(%rdi,%rsi,8),%esi
  404c78:	0f b7 bc f2 08 a0 40 	movzwl 0x40a008(%rdx,%rsi,8),%edi
  404c80:	0f b7 b4 f2 0a a0 40 	movzwl 0x40a00a(%rdx,%rsi,8),%esi
00000000004074b0 <unsigned long sums::use<sums::Normal>(sums::Normal, int)>:
0000000000407630 <unsigned long sums::use<sums::Fixed>(sums::Fixed, int)>:
00000000004077f0 <unsigned long sums::use<sums::Add<true> >(sums::Add<true>, int)>:
  407814:	65 44 0f b7 84 c6 08 	movzwl %gs:-0x3ff8(%rsi,%rax,8),%r8d
  40781e:	65 0f b7 84 c6 0a c0 	movzwl %gs:-0x3ff6(%rsi,%rax,8),%eax
  40783b:	65 41 0f b7 b4 c0 08 	movzwl %gs:-0x3ff8(%r8,%rax,8),%esi
  407845:	65 41 0f b7 84 c0 0a 	movzwl %gs:-0x3ff6(%r8,%rax,8),%eax
