#pragma once
#include "model.hpp"
static_assert(std::endian::native==std::endian::little && sizeof(wide)==8);
enum Width : u { Narrow, Overlap, Carry };

inline void exact(b*& out, const b* data, u n) {
    while (n>=32) {
        std::memcpy(out,data,32);
        out+=32; data+=32; n-=32;
    }
    if (n&16) { std::memcpy(out,data,16); out+=16; data+=16; }
    if (n&8)  { std::memcpy(out,data,8); out+=8; data+=8; }
    if (n&4)  { std::memcpy(out,data,4); out+=4; data+=4; }
    if (n&2)  { std::memcpy(out,data,2); out+=2; data+=2; }
    if (n&1)  *out++=*data;
}
template<Width mode> struct ReleaseWriter {
    b* out;
    wide pending=0;
    u tail=0, last=256, count=0;

    void small(u word, u n) {
        if constexpr (mode==Narrow) {
            if (n&2) {
                auto v=uint16_t(word);
                std::memcpy(out,&v,2);
                word>>=16;
                out+=2;
            }
            if (n&1) *out++=b(word);
        } else if constexpr (mode==Overlap) {
            if (n) { std::memcpy(out,&word,4); out+=n; }
        } else {
            // The caller supplied zeroes above the valid bytes.
            u shift=8*tail;
            pending|=wide(word)<<shift;
            tail+=n;
            if (tail>=8) {
                std::memcpy(out,&pending,8);
                out+=8;
                tail-=8;
                pending=wide(word)>>(64-shift); // n<=3 so shift>0 here
            }
        }
    }
    // A count byte can release zero through 255 copies of last.
    // No second count fits among the remaining at most two input bytes.
    [[gnu::noinline]] void exception(u word, u j, u n) {
        alignas(32) b buf[260];
        std::memcpy(buf,&word,4);
        u extra=buf[j];
        std::memset(buf+j,int(last),extra);
        last=256;
        count=0;
        u m=j+extra;
        while (++j<n) {
            b v=b(word>>(8*j));
            buf[m++]=v;
            count=(last==v) ? count+1 : 1;
            last=v;
        }
        if (m<4) {
            u v=0;
            std::memcpy(&v,buf,m);
            small(v,m);
        } else if constexpr (mode==Carry) {
            for (u i=0; i<m; ++i) small(buf[i],1);
        } else {
            exact(out,buf,m);
        }
    }
    void emit(carrier::Unit w) {
        u word=__builtin_bswap32(w.word<<8);
        // A common prefix can leave unused suffix bytes in the word.
        word&=0xffffffu>>(8*(3-w.d));
        for (u j=0; j<w.d; ++j) {
            if (count==4) { exception(word,j,w.d); return; }
            b v=b(word>>(j*8));
            count=(last==v) ? count+1 : 1;
            last=v;
        }
        small(word,w.d);
    }
    b* end() {
        if constexpr (mode==Carry) {
            assert(tail<8);
            b data[8];
            std::memcpy(data,&pending,8);
            exact(out,data,tail);
        }
        assert(count!=4);
        return out;
    }
};

template<u K> using Starts = std::array<u,K>;
template<u K,Width mode>
[[gnu::noipa]] u deliver(const Slot* __restrict lines, u count, Starts<K>& addr,
                         b* __restrict dst) {
    ReleaseWriter<mode> w{dst};
    auto x=addr;
    for (u i=0; i<count/K; ++i) {
        auto y=x;
        for (u j=0; j<K; ++j) x[j]=lines[y[j]/16].a[y[j]%16]&0x3fffffff;
        for (u j=0; j<K; ++j) w.emit(reorder::decode(lines[y[j]/16],y[j]%16));
    }
    for (u j=0; j<count%K; ++j) {
        u y=x[j];
        x[j]=lines[y/16].a[y%16]&0x3fffffff;
        w.emit(reorder::decode(lines[y/16],y%16));
    }
    addr=x;
    return u(w.end()-dst);
}
