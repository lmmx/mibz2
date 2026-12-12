#pragma once
// Exact block bit coordinates and independent canonical-code reconstruction.
// Trusted pinned inputs, with checked reads. No generation changes a header.
#include "burst.hpp"
#include <bit>
#include <cstring>
#include <span>
namespace payload {
using burst::u;using burst::b;using burst::wide;using burst::inf;using burst::V;using burst::Bytes;
struct Cursor {
    const Bytes&v;
    u pos=0;
    u read(u w){
        assert(w<=32&&wide(pos)+w<=v.size()*8);u t=0;
        while(w){
            u bit=pos&7,tk=std::min(w,8-bit);
            t=(t<<tk)|((v[pos>>3]>>(8-bit-tk))&((1u<<tk)-1));
            pos+=tk;w-=tk;
        }
        return t;
    }
    bool marker(){
        if(!(pos&7)&&pos/8==v.size())return false;
        u x=read(24),y=read(24);
        if(x==0x314159&&y==0x265359)return true;
        assert(x==0x177245&&y==0x385090);return false;
    }
};
struct Writer {
    Bytes&v;
    u pos;
    void put(u k,u x){
        assert(k<=20&&x<(1u<<k)&&wide(pos)+k<=v.size()*8);
        while(k){
            u bit=pos&7,tk=std::min(k,8-bit),shift=8-bit-tk;
            u mask=((1u<<tk)-1)<<shift;
            b&z=v.at(pos>>3);
            z=b((z&~mask)|(((x>>(k-tk))<<shift)&mask));
            pos+=tk;k-=tk;
        }
    }
};
struct Alphabet{
    std::array<u,258> len{},code{},ordered{};
    std::array<u,21> start{},amount{},offset{};
    void read(Cursor&c,u n){
        u z=c.read(5);
        for(u a=0;a<n;a++){
            while(c.read(1)){z+=c.read(1)?-1u:1u;assert(z>0&&z<=20);}
            assert(z&&z<=20);len[a]=z;
        }
        u p=0,k=0;
        for(u w=1;w<=20;w++){
            k*=2;start[w]=k;offset[w]=p;
            for(u a=0;a<n;a++)if(len[a]==w){
                assert(k<(1u<<w));code[a]=k++;ordered[p++]=a;
            }
            amount[w]=p-offset[w];
        }
        assert(p==n);
    }
    u get(Cursor&c)const{
        u x=0;
        for(u w=1;w<=20;w++){
            x=x*2+c.read(1);
            if(x-start[w]<amount[w])return ordered[offset[w]+(x-start[w])];
        }
        assert(false);return 0;
    }
};
struct Front{
    std::array<b,256> s{};
    u n=0;
    b pop(u i){
        assert(i<n);b a=s[i];std::memmove(s.data()+1,s.data(),i);s[0]=a;return a;
    }
    u rank(b a){
        u i=0;while(i<n&&s[i]!=a)++i;
        assert(i<n);pop(i);return i;
    }
    bool operator==(const Front&o)const{return n==o.n&&!std::memcmp(s.data(),o.s.data(),n);}
};
struct Run {u x,w,s;};
struct Block {
    u start=0,beg=0,end=0,n=0,p=0,crc=0;
    Front used;
    Bytes which,l;
    V<Alphabet> tables;
    V<u> bits,symbol;
    V<Run> runs;
    const Alphabet&book(u j)const{return tables[which.at(j/50)];}
    void parse(Cursor&c){
        start=c.pos-48;crc=c.read(32);assert(!c.read(1));p=c.read(24);
        used={};
        u flags=c.read(16);
        for(u a=0;a<16;a++)if((flags>>(15-a))&1){
            u h=c.read(16);
            for(u j=0;j<16;j++)if(h>>(15-j)&1)used.s[used.n++]=b(16*a+j);
        }
        u g=c.read(3),cnt=c.read(15);
        assert(g>=2&&g<=6&&cnt);
        Front order;order.n=g;
        std::iota(order.s.begin(),order.s.end(),0);which.resize(cnt);
        for(auto&a:which){u i=0;while(c.read(1))++i;a=order.pop(i);}
        tables.assign(g,{});
        for(auto&t:tables)t.read(c,used.n+2);
        beg=c.pos;
        Front h=used;symbol.clear();bits.clear();l.clear();u z=1;
        for(u i=0;;i++){
            bits.push_back(c.pos);u v=book(i).get(c);symbol.push_back(v);
            if(v==used.n+1)break;
            if(v<2){assert(z<=900000);l.insert(l.end(),z*(v+1),h.s[0]);z*=2;}
            else {z=1;l.push_back(h.pop(v-1));}
            assert(l.size()<=900000);
        }
        bits.push_back(c.pos);end=c.pos;n=l.size();assert(n&&p<n);
        runs.clear();
        for(u i=0;i<n;){
            u j=i+1;while(j<n&&l[j]==l[i])++j;
            runs.push_back({i,j-i,0});i=j;
        }
        // Rebuild the exact symbol stream from maximal runs with their
        // individual MTF moves and bijective binary zero counts.
        h=used;u j=0;
        auto emit=[&](u v){assert(symbol.at(j++)==v);};
        for(auto&r:runs){
            r.s=j;u m=h.rank(l[r.x]);u w=r.w;
            if(m){emit(m+1);--w;}
            while(w){--w;emit(w&1);w>>=1;}
        }
        emit(used.n+1);assert(j==symbol.size());
    }
    void encode(Bytes&v,std::span<const u> codes)const{
        assert(codes.size()==symbol.size());Writer w{v,beg};
        for(u i=0;i<codes.size();i++){
            auto&d=book(i);u a=codes[i];assert(a<used.n+2);
            w.put(d.len[a],d.code[a]);
        }
        assert(w.pos==end);
    }
};
inline constexpr u poly=0x04c11db7u;
inline constexpr auto crctab=[](){
    std::array<u,256> t{};
    for(u i=0;i<256;i++){
        u x=i<<24;
        for(u k=0;k<8;k++)x=(x<<1)^((0u-(x>>31))&poly);
        t[i]=x;
    }
    return t;
}();
inline u feed(u crc,b a){return (crc<<8)^crctab[(crc>>24)^a];}
struct Lap{
    V<u> psi,when,before;
    Bytes raw,decoded,cut;
    V<u> prefix;
    // prefix[d] = CRC of first d decoded bytes from zero.
    void trace(const Block&z){
        std::array<u,256> c{};
        for(auto a:z.l)c[a]++;
        std::exclusive_scan(c.begin(),c.end(),c.begin(),0u);
        psi.resize(z.n);
        for(u i=0;i<z.n;i++)psi[c[z.l[i]]++]=i;
        when.resize(z.n);before.resize(z.n);cut.resize(z.n);
        raw.clear();decoded.clear();prefix.clear();prefix.push_back(0);
        u x=z.p,y=0,last=256,crc=~0u;
        for(u i=0;i<z.n;i++){
            assert(!i||x!=z.p);when[x]=i;before[x]=decoded.size();
            // No quartet immediately before a safe seam. Unequal
            // adjacent letters across the seam are checked separately.
            cut[x]=(i>=4&&!(raw[i-1]==raw[i-2]&&raw[i-2]==raw[i-3]&&raw[i-3]==raw[i-4]));
            x=psi[x];b a=z.l[x];raw.push_back(a);
            auto out=[&](b v){decoded.push_back(v);prefix.push_back(feed(prefix.back(),v));crc=feed(crc,v);};
            if(y==4){while(a--)out(b(last));last=256;y=0;}
            else {out(a);y=last==a?y+1:1;last=a;}
        }
        assert(x==z.p&&y!=4&&~crc==z.crc);
    }
};
template<class F> void each(const char*filename,F action){
    std::ifstream in(filename,std::ios::binary);assert(in);
    Bytes data((std::istreambuf_iterator<char>(in)),{});Bytes back=data;
    Cursor c{data};Block z;Lap l;u i=0,s=0;wide n=0;
    while(c.pos<data.size()*8){
        assert(c.read(32)==0x425a6839);
        u combined=0;
        while(c.marker()){
            z.parse(c);z.encode(back,z.symbol);l.trace(z);
            combined=std::rotl(combined,1)^z.crc;
            n+=l.decoded.size();action(i++,z,l,data);++s;
        }
        assert(c.read(32)==combined);
        while(c.pos&7)assert(!c.read(1));
    }
    assert(data==back&&i==431&&n==209700196);
    std::cerr<<"verified "<<s<<" blocks, "<<n<<" decoded bytes, "<<c.pos<<" file bits\n";
}
}
