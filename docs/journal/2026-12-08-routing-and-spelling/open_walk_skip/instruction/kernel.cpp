// Independent, fixed-capacity C++ instruction experiment. No oracle reads.
// One worker. Inputs, dictionary, bounds and one-cycle property checked by driver.
#include "kernel.hpp"
#include <immintrin.h>

namespace {
enum Mode { Plain, Decisions, Tape };
struct OpenRun { U row, start, round; };
struct Slot {
    U x, a, off, base;
    B* slab;
    U prev;
    OpenRun run[2];
};
constexpr U none=~0u;
#define INLINE_IR inline __attribute__((always_inline))
#define OUT_IR __attribute__((noinline))
#ifdef INLINE_POLICY
#define POLICY_IR INLINE_IR
#else
#define POLICY_IR OUT_IR
#endif

// Avoid opaque library copies in the counted translation unit.
INLINE_IR void move_bytes(B* dst, const B* src, U n) {
    while (n>=32) {
        _mm256_storeu_si256((__m256i*)dst,_mm256_loadu_si256((const __m256i*)src));
        dst+=32; src+=32; n-=32;
    }
    while (n) { *dst++=*src++; --n; }
}
OUT_IR void flush(BlockIR& b, Slot& s) {
    U id=b.used++;
    b.seg[s.a].map[s.base/S]=id;
    move_bytes(b.full+id*S,s.slab,S);
    s.base+=S;
    s.off=0;
}
OUT_IR void spill(BlockIR& b, Slot& s, U code, U n) {
    const B* p=b.dict[code].v;
    if (n==255) {
        U v[2];
        __builtin_memcpy(v,p,8);
        p=b.spelling+v[0]; n=v[1];
    }
    while (n) {
        U k=n<S-s.off ? n:S-s.off;
        move_bytes(s.slab+s.off,p,k);
        p+=k; s.off+=k; n-=k;
        if (s.off==S) flush(b,s);
    }
}
INLINE_IR void emit_word(BlockIR& b, Slot& s, U word) {
    s.x=word&b.mask;
    U code=word>>b.bits;
    U n=b.len[code];
    if (__builtin_expect(n!=255 && s.off<=S-16,1)) {
        __builtin_memcpy(s.slab+s.off,b.dict[code].v,16);
        s.off+=n;
    } else spill(b,s,code,n);
}

// The second publication comes from the opposite side. Commit a fresh
// winner only if better, tie toward +1. Old versions are immutable. This
// works without an age filter because every visible offer is eligible.
POLICY_IR void publish(BlockIR& b, Slot* lanes, U* issued, U i, U k,
                    U dir, OpenRun u, U d, U length) {
    U z=dir ? -1u:1u, key=u.row+z, old=b.e[key], original=old&low;
    ++b.offers;
    if (original>=escape) {
        const Cert& prior=b.log[original-escape];
        if (d<prior.steps() || (d==prior.steps() && dir)) return;
        original=prior.original;
    }
    U id=b.offers-1;
    b.log[id]={u.start|(lanes[i].a<<20),length|(d<<20),
               (lanes[i].x+z)|((d>>12)<<18),original};
    U head=(old&~low)|(escape+id);
    b.e[key]=head;
    for (U j=i; j<k; ++j) if (lanes[j].x==key) issued[j]=head;
}

// Flag is 1 on good rows, 0 at cuts. On arrival at a cut close before
// selecting. A start is captured at the first good row after a cut. A
// jump invalidates starts and pretends that both last flags were good.
POLICY_IR void change(BlockIR& b, Slot* lanes, U* issued, U i, U k, U round, U mask) {
    Slot& s=lanes[i];
    U pos=s.base+s.off, changes=s.prev^mask;
    s.prev=mask;
    for (U j=0; j<2; ++j) if ((changes>>j)&1) {
        auto& u=s.run[j];
        if ((mask>>j)&1) u={s.x,pos,round};
        else if (u.row!=none && round-u.round>=2)
            publish(b,lanes,issued,i,k,j,u,round-u.round,pos-u.start);
    }
}
OUT_IR void jump(BlockIR& b, Slot& s, const Cert& c) {
    Segment& seg=b.seg[s.a];
    seg.log[seg.count++]={s.base+s.off,c.src,c.span()};
    s.x=c.land();
    b.jump_steps+=c.steps()-1;
}
template<Mode mode>
INLINE_IR void step(BlockIR& b, Slot* lanes, U* issued, U i, U k, U round) {
    Slot& s=lanes[i];
    U word=issued[i]&~tag;
    if constexpr (mode==Decisions) {
        U mask=word>>29;
        if (mask!=s.prev) {
            change(b,lanes,issued,i,k,round,mask);
            word=issued[i]&~tag;
        }
    }
    if constexpr (mode!=Plain) {
        word&=low;
        if (__builtin_expect(word>=escape,0)) {
            const Cert& c=b.log[word-escape];
            if (mode==Tape || b.take) {
                jump(b,s,c);
                if constexpr (mode==Decisions) {
                    s.prev=3;
                    s.run[0].row=s.run[1].row=none;
                }
                return;
            }
            word=c.original;
        }
    }
    emit_word(b,s,word);
}

OUT_IR void finish(BlockIR& b, Slot& s) {
    if (s.off==S) flush(b,s);
    Segment& seg=b.seg[s.a];
    move_bytes(seg.tail,s.slab,s.off);
    seg.length=s.base+s.off;
    seg.end=s.x;
}

template<Mode mode>
OUT_IR bool start(BlockIR& b, Slot* lanes, U i, U& next, U round) {
    while (next<16) {
        Slot& s=lanes[i];
        s.a=next++;
        s.x=b.anchors[s.a];
        s.base=s.off=s.prev=0;
        U w[4];
        w[i]=b.e[s.x];
        step<mode>(b,lanes,w,i,i+1,round);
        if (!(b.e[s.x]&tag)) return true;
        finish(b,s);
    }
    return false;
}

template<Mode mode, U k>
OUT_IR void batch(BlockIR& b, Slot* lanes, U& round, U& done) {
    // Trusted cycles. A tag always stops the batch before any lane can
    // consume another anchor. Refill never advances a continuing lane.
    for (;;) {
        U w[k], combined=0;
        for (U i=0;i<k;++i) { w[i]=b.e[lanes[i].x]; combined|=w[i]; }
        if (combined&tag) break;
        ++round;
        for (U i=0;i<k;++i) step<mode>(b,lanes,w,i,k,round);
        done+=k;
    }
}

template<Mode mode>
void walk(BlockIR& b) {
    for (auto x:b.anchors) b.e[x]|=tag;
    U k=0, next=0, round=0, done=0;
    Slot lanes[4]{};
    while (k<4) {
        lanes[k].slab=b.active[k];
        if (!start<mode>(b,lanes,k,next,round)) break;
        ++k;
    }
    while (k) {
        switch (k) {
            case 4: batch<mode,4>(b,lanes,round,done); break;
            case 3: batch<mode,3>(b,lanes,round,done); break;
            case 2: batch<mode,2>(b,lanes,round,done); break;
            default: batch<mode,1>(b,lanes,round,done);
        }
        for (U i=0;i<k;) {
            if (b.e[lanes[i].x]&tag) {
                finish(b,lanes[i]);
                if (!start<mode>(b,lanes,i,next,round)) {
                    lanes[i]=lanes[--k];
                    continue;
                }
            }
            ++i;
        }
    }
    b.dispatch=done+next;
    for (auto x:b.anchors) b.e[x]&=~tag;
}

struct Rle {
    B* dst;
    U prev, count;
};
// One common scalar decoder across arbitrary seams. No timing claim for
// the Rust SIMD bridge. CRC is identical for equal decoded output, outside.
OUT_IR void consume(Rle& r, const B* p, U n) {
    U prev=r.prev, count=r.count;
    B* dst=r.dst;
    for (U i=0;i<n;++i) {
        U ch=p[i];
        if (count==4) {
            for (U j=0;j<ch;++j) *dst++=B(prev);
            count=0; prev=256;
        } else {
            *dst++=B(ch);
            count=ch==prev ? count+1 : 1;
            prev=ch;
        }
    }
    r={dst,prev,count};
}
OUT_IR void feed(BlockIR& b, Rle& r, Segment& s, U p, U n) {
    U end=p+n, full=(s.length/S)*S;
    while (p<end && p<full) {
        U a=p/S, i=a+1, id=s.map[a];
        while (i*S<end && i*S<full && s.map[i]==id+i-a) ++i;
        U hi=end<i*S ? end:i*S;
        consume(r,b.full+id*S+p%S,hi-p);
        p=hi;
    }
    if (p<end) consume(r,s.tail+(p-full),end-p);
}
}

extern "C" void assemble_ir(BlockIR* state) {
    BlockIR& b=*state;
    Rle r{b.decoded,256,0};
    U a=0;
    for (U i=0;i<16;++i) {
        auto& s=b.seg[a];
        U q=0;
        for (U j=0;j<s.count;++j) {
            auto v=s.log[j];
            if (q<v.boundary) feed(b,r,s,q,v.boundary-q);
            feed(b,r,b.seg[v.src>>20],v.src&0xfffff,v.len);
            q=v.boundary;
        }
        if (q<s.length) feed(b,r,s,q,s.length-q);
        U x=s.end;
        a=0;
        while (b.anchors[a]!=x) ++a;
    }
    b.out=U(r.dst-b.decoded);
    b.pending=r.count;
}

extern "C" void prepare_ir(BlockIR* state) {
    BlockIR& b=*state;
    for (U x=0;x+1<b.m;++x) {
        U l=b.e[x]&low, r=b.e[x+1];
        if (l+1==r && (l>>b.bits)==(r>>b.bits)) {
            b.e[x]|=1u<<29;
            b.e[x+1]|=1u<<30;
        }
    }
    for (U x:b.anchors) {
        if (x) b.e[x-1]&=~(1u<<29);
        if (x+1<b.m) b.e[x+1]&=~(1u<<30);
    }
}
extern "C" void restore_ir(BlockIR* state) {
    BlockIR& b=*state;
    for (U i=0;i<b.m;++i) {
        U w=b.e[i]&low;
        b.e[i]=w<escape ? w:b.log[w-escape].original;
    }
}
extern "C" void plain_ir(BlockIR* b) { walk<Plain>(*b); }
extern "C" void decisions_ir(BlockIR* b) { walk<Decisions>(*b); }
extern "C" void tape_ir(BlockIR* b) { walk<Tape>(*b); }
