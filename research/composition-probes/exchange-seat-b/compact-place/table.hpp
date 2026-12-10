// Primitive blocks in the census have 65,112..231,600 retained rows.
// Real and auxiliary slots share an 18-bit coordinate. Final physical
// offsets are bitwise-complemented and therefore negative.
using Cell=std::int32_t;
constexpr U cbits=18, coord_limit=1U<<cbits, target_mask=coord_limit-1;
constexpr U part=(1U<<(31-cbits))-1; // max length for every possible signed displacement
extern "C" { W small_forward_ir=0,small_reverse_ir=0; }

__attribute__((noinline)) U compact_forward(const Span* spans,int count,const U* queue,Cell* H,U m) {
    asm volatile("# count_compact_forward");
    U used=m;
    for (int b=0;b<count;++b) {
        const auto s=spans[b];
        if (s.len) {
            W head=W(s.len)<<cbits;
            for (size_t i=0;i<s.count;++i) {
                U y=queue[i],x=s.x+i;
                W cursor=head+y;
                for (Cell step=H[y];step>0;step=H[U(cursor)&target_mask]) cursor+=U(step);
                if (cursor<(W(part+1)<<cbits)) {
                    H[x]=Cell(cursor-x);
                    continue;
                }
                U d=cursor>>cbits;
                y=U(cursor)&target_mask;
                while (d>part) {
                    if (used==coord_limit) return 0; // capacity fallback, never taken on the measured set
                    H[x]=Cell((part<<cbits)+used-x);
                    x=used++;
                    d-=part;
                }
                H[x]=Cell((d<<cbits)+y-x);
            }
        }
        queue+=s.count;
    }
    return used;
}

static inline U compact_position(Cell* H,U x) {
    W cursor=U(H[x])+W(x);
    Cell target=H[U(cursor)&target_mask];
    while (target>0) { // an auxiliary slot; real destination rows are finalized
        cursor+=U(target);
        target=H[U(cursor)&target_mask];
    }
    U offset=U(~target)-U(cursor>>cbits);
    H[x]=~Cell(offset);
    return offset;
}
