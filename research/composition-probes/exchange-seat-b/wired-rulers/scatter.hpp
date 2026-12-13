// A completed block leaves only offsets (< 2^20) in H. A live jump is
// at least 2^32 - m, so a recycled table needs no full-block clear.
extern "C" { W forward_ir=0, reverse_ir=0; }

__attribute__((noinline)) void forward(const Span* spans,int count,const U* queue,W* H) {
    asm volatile("# count_place_forward");
    for (int b=0;b<count;++b) {
        const auto s=spans[b];
        if (s.len) {
            W head=W(s.len)<<32;
            for (size_t i=0;i<s.count;++i) {
                U y=queue[i];
                W cursor=head+y;
                for (W z=H[y];z>(1U<<20);z=H[U(cursor)]) cursor+=z;
                H[s.x+i]=cursor-(s.x+i);
            }
        }
        queue+=s.count;
    }
}

struct Word { const Byte* data; U size; };

static inline U place(W* H,U x) {
    W stop=H[x]+x;
    U offset=U(H[U(stop)])-U(stop>>32);
    H[x]=offset;
    return offset;
}

template<unsigned N> __attribute__((always_inline)) static inline void small_span(
        W* H,const Span& s,const Word& w,Byte* out) {
    array<Byte,N> first,last;
    std::memcpy(first.data(),w.data,N);
    if constexpr(N>1) std::memcpy(last.data(),w.data+w.size-N,N);
    for (U i=s.count;i;) {
        U offset=place(H,s.x+--i);
        std::memcpy(out+offset,first.data(),N);
        if constexpr(N>1) std::memcpy(out+offset+w.size-N,last.data(),N);
    }
}

__attribute__((noinline)) void reverse_place(const Span* spans,int count,const Word* words,U bits,
                                             U mark,U n,W* H,Byte* out) {
    asm volatile("# count_place_reverse");
    H[mark]=n; // closing target; primary's own word starts at zero
    for (int b=count;b;) {
        const auto s=spans[--b];
        auto w=words[s.pack>>bits];
        if (!s.len) {
            for (U i=0;i<w.size;++i) out[i]=w.data[i];
        } else if (w.size==1) small_span<1>(H,s,w,out);
        else if (w.size<4) small_span<2>(H,s,w,out);
        else if (w.size<8) small_span<4>(H,s,w,out);
        else if (w.size<16) small_span<8>(H,s,w,out);
        else if (w.size<=32) small_span<16>(H,s,w,out);
        else {
            for (U i=s.count;i;) {
                U at=place(H,s.x+--i);
                for (U j=0;j<w.size-16;j+=16) std::memcpy(out+at+j,w.data+j,16);
                std::memcpy(out+at+w.size-16,w.data+w.size-16,16);
            }
        }
    }
}
