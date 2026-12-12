#pragma once
// Experimental transducer for the trusted full pin. No supplied endpoints.
#include <algorithm>
#include <array>
#include <cassert>
#include <cstdint>
#include <cstring>
#include <immintrin.h>
namespace actions {
using std::max;
using std::min;
using std::fill_n;
using B=uint8_t;
using P=uint32_t;
using U=uint64_t;
using Pair=uint16_t;
using X=__m128i;
struct Codes {
    int n,eob,width;
    int words[21],open[21],layer[21],end[21];
    int primary[256],len[256],code[256],symbol[256];
    void set(const B *lens,int a){
        assert(a<=256);
        n=a;eob=a-1;width=0;
        fill_n(words,21,0);
        for(int i=0;i<a;i++)words[lens[i]]++,width=max(width,int(lens[i]));
        int cursor[21],tot=0,k=0;
        open[0]=1;layer[0]=0;
        for(int d=1;d<=width;d++){
            cursor[d]=tot;
            open[d]=2*open[d-1]-words[d];
            layer[d]=layer[d-1]+open[d-1];
            assert(open[d]>=0&&layer[d]<256);
            tot+=words[d];
            end[d]=(k*=2)+words[d];k=end[d];
        }
        assert(!open[width]&&layer[width]==a-1);
        for(int i=0;i<a;i++){
            int d=lens[i],j=cursor[d]++;
            len[j]=primary[i]=d;symbol[j]=i;
        }
        for(int d=1;d<=width;d++)for(int j=cursor[d]-words[d];j<cursor[d];j++)
            code[j]=end[d]+j-cursor[d];
    }
    inline int exception(const B *data,int pos)const{
        P x;
        memcpy(&x,data+(pos>>3),4);x=__builtin_bswap32(x)<<(pos&7);
        int past=0;
        for(int d=1;d<=width;d++){
            past+=words[d];
            int j=x>>(32-d);
            if(j<end[d])return symbol[past+j-end[d]];
        }
        __builtin_trap();
    }
};
struct alignas(8) Profile {
    B x[8];
    int operator[](int i)const{return x[i];}
    B &operator[](int i){return x[i];}
    X packed()const{return _mm_loadl_epi64((const X*)x);}
    static Profile unpack(X u){
        Profile p;_mm_storel_epi64((X*)p.x,u);return p;
    }
    Profile join(Profile y)const{
        return unpack(_mm_max_epu8(packed(),y.packed()));
    }
    bool within(Profile v)const{
        return _mm_testz_si128(_mm_subs_epu8(packed(),v.packed()),_mm_set1_epi8(-1));
    }
    static Profile parent(Profile u,Profile v){
        return unpack(_mm_slli_si128(_mm_add_epi8(u.packed(),v.packed()),1));
    }
};
struct Node{
    int child[2];
    B id,shape,count,lo;
    Profile v;
};
struct Frontier{
    Node t[256];
    int ordinal[256];
    B perm[256],symbol_at[256],depth[256];
    int rep[32],cols[2],selected,h;
    Profile maximum;
    B memberBank[32];
    int parent(const Codes &c,int d,int j)const{
        return c.layer[d-1]+(j>>1);
    }
    bool build(const Codes &c,int H){
        h=H;
        fill_n(t,c.layer[H],Node{});
        cols[0]=cols[1]=1;
        selected=0;
        for(int j=0;j<c.n&&c.len[j]<=H;j++){
            if(c.symbol[j]==c.eob){ordinal[j]=-1;continue;}
            int d=c.len[j],r=(1<<d)-1-c.code[j];
            t[parent(c,d,r)].child[1-(r&1)]=-1-selected;
            ordinal[j]=selected;
            perm[selected++]=c.symbol[j];
        }
        if(!selected)return false;
        int shapes=0,used[2][64]{};
        P keys[64]{};
        maximum=Profile{};
        for(int d=H-1;d>=0;--d){
            for(int j=0;j<c.open[d];j++){
                int i=c.layer[d]+j;
                Node &u=t[i];
                P shape=0;
                Profile v[2]{};
                int lo=256,total=0;
                for(int b=0;b<2;b++){
                    int z=u.child[b];
                    int s=0;
                    if(z<0){
                        s=1;
                        fill_n(v[b].x,8,1);
                        lo=min(lo,-1-z);
                        total++;
                    }else if(z){
                        auto &w=t[z];
                        s=w.shape;
                        v[b]=w.v;
                        lo=min(lo,int(w.lo));
                        total+=w.count;
                    }
                    shape|=P(s)<<(b*8);
                }
                if(!total)continue;
                u.count=total;u.lo=lo;
                u.v=Profile::parent(v[0],v[1]);
                maximum=maximum.join(u.v);
                if(i){
                    // A cut with possible uncompleted live continuation is
                    // its own column. Matched short shapes share eight slots.
                    if(u.v[7]<total)shape|=P(i)<<16;
                    int id=0;
                    while(id<shapes&&keys[id]!=shape)id++;
                    assert(id<63);
                    if(id==shapes)keys[shapes++]=shape;
                    u.shape=id+2;
                    int a=1-(j&1);
                    int &p=used[a][id];
                    if(!p){
                        if(cols[a]==16)return false;
                        p=cols[a]++;
                        rep[16*a+p]=i;
                    }
                    u.id=p;
                    p=(p+16)&127;
                    if(p<16)p=0;
                    t[parent(c,d,j)].child[a]=i;
                    symbol_at[128*a+u.id]=lo;
                    depth[128*a+u.id]=d;
                }else{
                    rep[0]=rep[16]=0;
                    depth[0]=depth[128]=symbol_at[0]=symbol_at[128]=0;
                }
            }
        }
        return true;
    }
};
// Counts of tails with exactly k symbols and b bits.
struct Needs {
    int a[7][7]{};
    void init(const Codes &c,int h){
        a[0][0]=1;
        for(int b=1;b<=6;b++)for(int k=1;k<=b;k++)
            for(int d=1;d<=min(h,b);d++)
                a[k][b]+=a[k-1][b-d]*(c.words[d]-(d==c.primary[c.eob]));
    }
    Profile demand(Profile v)const{
        Profile p{};p[0]=1;
        for(int i=1;i<=7;i++){
            int n=0;
            for(int d=1;d<=8-i;d++)n+=v[d]*a[i-1][7-d];
            assert(n<256);
            p[i]=(n+7)/8;
        }
        return p;
    }
    static int size(Profile v){
        return _mm_cvtsi128_si32(_mm_sad_epu8(v.packed(),_mm_setzero_si128()));
    }
};
struct Distribution {
    int n;
    Profile bank[32];
    Profile blocks;
    int offset[8];
    B counts[32];
    bool arrange(const Codes &c,Frontier &z,bool single){
        Needs space{};
        space.init(c,z.h);
        auto one=space.demand(z.maximum);
        if(space.size(one)<=32){
            n=1;bank[0]=z.maximum;blocks=one;
            fill_n(z.memberBank,32,0);
        }else{
            if(single)return false;
            n=0;blocks=Profile{};
            for(int a=0;a<2;a++)for(int j=0;j<z.cols[a];j++)
                blocks=blocks.join(space.demand(z.t[z.rep[16*a+j]].v));
            if(space.size(blocks)>32)return false;
            // First admissible bank. No optimization or subset search.
            for(int a=0;a<2;a++)for(int j=0;j<z.cols[a];j++){
                int label=16*a+j;auto v=z.t[z.rep[label]].v;
                int b=0;
                for(;b<n;b++){
                    if(v.within(bank[b]))break;
                    auto joined=bank[b].join(v);
                    auto u=blocks.join(space.demand(joined));
                    if(space.size(u)<=32){
                        bank[b]=joined;blocks=u;break;
                    }
                }
                if(b==n)bank[n++]=v;
                z.memberBank[label]=b;
            }
        }
        fill_n(counts,32,0);
        int q=0;
        for(int j=0;j<=7;j++){
            offset[j]=8*q;
            fill_n(counts+q,blocks[j],j);
            q+=blocks[j];
        }
        return true;
    }
};
} // namespace actions
