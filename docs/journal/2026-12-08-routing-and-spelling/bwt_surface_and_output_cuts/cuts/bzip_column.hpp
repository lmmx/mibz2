// Compute LF stripe crossings directly from bzip2 run records. Input is either
// a bzip2 file or a byte-range window. The census includes only whole blocks.
// Build: c++ -std=c++17 -O3 stripe_crossing_census.cpp -o stripe_crossing_census
// Run: ./stripe_crossing_census window1.bin [window2.bin ...] > census.csv
#include <algorithm>
#include <array>
#include <cassert>
#include <cstdint>
#include <exception>
#include <fstream>
#include <iostream>
#include <iterator>
#include <stdexcept>
#include <string>
#include <vector>

using Byte = unsigned char;
struct Incomplete {};
struct Reader {
    const std::vector<Byte>& data;
    std::size_t bit;
    unsigned read(int k) {
        if (bit+k > 8*data.size()) throw Incomplete{};
        unsigned result=0;
        while (k) {
            const int avail=8-int(bit%8), take=std::min(k,avail);
            result=(result<<take) | ((data[bit/8]>>(avail-take)) & ((1U<<take)-1));
            k-=take;
            bit+=take;
        }
        return result;
    }
};

struct Huffman {
    std::array<int,21> first{}, count{}, base{};
    std::vector<int> syms;
    void init(const std::vector<int>& lengths) {
        for (int x:lengths) ++count.at(x);
        for (int h=1; h<=20; ++h) {
            first[h]=2*(first[h-1]+count[h-1]);
            base[h]=syms.size();
            for (int i=0; i<int(lengths.size()); ++i)
                if (lengths[i]==h) syms.push_back(i);
        }
    }
    int read(Reader& in) const {
        int code=0;
        for(int h=1; h<=20; ++h) {
            code=2*code+in.read(1);
            const int idx=code-first[h];
            if(idx>=0 && idx<count[h]) return syms[base[h]+idx];
        }
        throw std::runtime_error("invalid Huffman code");
    }
};

struct Run { int source, dest, len, symbol; };
struct Column {
    std::vector<Run> runs;
    int n=0, primary=0;
    std::uint32_t crc=0;
};

Column unpack(Reader& in) {
    Column col;
    col.crc=in.read(32);
    if(in.read(1)) throw std::runtime_error("randomized block");
    col.primary=in.read(24);
    unsigned used=in.read(16);
    std::vector<int> mtf;
    for(int g=0;g<16;++g) if((used>>(15-g))&1U) {
        unsigned mask=in.read(16);
        for(int j=0;j<16;++j) if((mask>>(15-j))&1U) mtf.push_back(16*g+j);
    }
    int alpha=mtf.size()+2, groups=in.read(3), selectors=in.read(15);
    if(groups<2 || groups>6 || !selectors) throw std::runtime_error("invalid selectors");
    std::vector<int> order(groups), which;
    for(int i=0;i<groups;++i)order[i]=i;
    for(int i=0;i<selectors;++i) {
        int pos=0;
        while(in.read(1)) ++pos;
        if(pos>=groups)throw std::runtime_error("invalid selector index");
        int g=order[pos];which.push_back(g);
        std::rotate(order.begin(),order.begin()+pos,order.begin()+pos+1);
    }
    std::vector<Huffman> huff(groups);
    for(int g=0;g<groups;++g) {
        int h=in.read(5);std::vector<int> lengths;
        for(int s=0;s<alpha;++s) {
            while(in.read(1)) h+=in.read(1)?-1:1;
            if(h<1||h>20)throw std::runtime_error("invalid code length");
            lengths.push_back(h);
        }
        huff[g].init(lengths);
    }
    std::array<int,256> counts{};
    auto append=[&](int c,int len) {
        if(len<=0)return;
        if(col.n+len>900000)throw std::runtime_error("oversized block");
        if(col.runs.empty()||col.runs.back().symbol!=c)
            col.runs.push_back({col.n,0,len,c});
        else col.runs.back().len+=len;
        counts[c]+=len;
        col.n+=len;
    };
    int zeros=0,mult=1;
    for(int index=0;;++index) {
        if(index/50>=selectors)throw std::runtime_error("missing selector");
        int s=huff[which[index/50]].read(in);
        if(s<2) {
            if(mult>900000)throw std::runtime_error("invalid zero run");
            zeros+=(s+1)*mult;mult*=2;continue;
        }
        append(mtf[0],zeros);
        zeros=0;mult=1;
        if(s==alpha-1)break;
        int j=s-1,c=mtf[j];
        std::rotate(mtf.begin(),mtf.begin()+j,mtf.begin()+j+1);
        append(c,1);
    }
    int sum=0;
    for(int& count:counts){int old=count;count=sum;sum+=old;}
    for(auto& run:col.runs){run.dest=counts[run.symbol];counts[run.symbol]+=run.len;}
    return col;
}

// Optional independent byte-level check on the parser and LF orientation.
std::size_t checked_bytes(const Column& col) {
    std::array<std::uint32_t,256> table{};
    for(std::uint32_t i=0;i<256;++i) {
        std::uint32_t v=i<<24;
        for(int j=0;j<8;++j) v=v>>31 ? (v<<1)^0x04c11db7U : v<<1;
        table[i]=v;
    }
    std::vector<unsigned> inverse(col.n);
    for(auto run:col.runs) {
        for(int i=0;i<run.len;++i) {
            inverse[run.dest+i]=(unsigned(run.source+i)<<8)|unsigned(run.symbol);
        }
    }
    int row=col.primary, previous=-1, streak=0;
    std::uint32_t crc=~std::uint32_t(0);
    std::size_t decoded=0;
    for(int j=0;j<col.n;++j) {
        unsigned v=inverse.at(row);
        row=v>>8;
        int c=v&255, literal=c, copies=1;
        if(streak==4) {
            copies=c; literal=previous;
            previous=-1; streak=0;
        } else {
            streak=(c==previous)?streak+1:1;
            previous=c;
        }
        decoded+=copies;
        while(copies-->0)crc=(crc<<8)^table[(crc>>24)^literal];
    }
    if(streak==4 || (~crc)!=col.crc) throw std::runtime_error("decoded block CRC mismatch");
    return decoded;
}

