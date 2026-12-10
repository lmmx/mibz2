// The upper twenty bits store encoded length; the low twenty store the
// absolute endpoint. Completed offsets have length field zero.
constexpr W row_mask=(1U<<20)-1, five_mask=(1ULL<<40)-1;
extern "C" { W five_forward_ir=0,five_reverse_ir=0; }

static inline W read_five(const Byte* H,U x) {
    W value;
    std::memcpy(&value,H+size_t(x)*5,8); // three padding bytes after the last slot
    return value&five_mask;
}
static inline void write_five(Byte* H,U x,W value) {
    Byte* p=H+size_t(x)*5;
    U low=U(value);
    std::memcpy(p,&low,4);
    p[4]=Byte(value>>32);
}
__attribute__((noinline)) void five_forward(const Span* spans,int count,const U* queue,Byte* H) {
    asm volatile("# count_five_forward");
    for (int b=0;b<count;++b) {
        auto s=spans[b];
        if (s.len) {
            for (U i=0;i<s.count;++i) {
                U y=queue[i];
                W lens=W(s.len)<<20;
                for (W step=read_five(H,y);step>row_mask;step=read_five(H,y)) {
                    lens+=step&~row_mask;
                    y=U(step&row_mask);
                }
                write_five(H,s.x+i,lens+y);
            }
        }
        queue+=s.count;
    }
}
static inline U five_position(Byte* H,U x) {
    W jump=read_five(H,x);
    U y=U(jump&row_mask),offset;
    std::memcpy(&offset,H+size_t(y)*5,4); // target finalized in reverse order
    offset-=U(jump>>20);
    write_five(H,x,offset);
    return offset;
}
