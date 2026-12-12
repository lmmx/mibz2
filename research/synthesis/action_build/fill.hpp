#pragma once
#include "construct.hpp"
namespace actions{
struct Dictionary {
    alignas(64) U words[32][256];
    B base[256],bank[256],list[256];
    int n;
    template<bool one> inline U lookup(B state,B token)const{
        int b=one?0:bank[state];
        U w=words[b][token];
        return (w&~U(255))|list[B(base[state]+w)];
    }
};
struct Suffix {
    B exit,full,n;
    int node;
    U letters;
};
struct alignas(64) Products {
    Pair packed[32][128];
    Pair suffix[32][128];
    void initialize(const Frontier &q,const Distribution &budget,Dictionary &d){
        Suffix v[128];
        v[1]={0,1,0,0,0};
        for(int k=2;k<128;k++){
            auto x=v[k/2];
            if(x.node>=0){
                int u=q.t[x.node].child[k&1];
                if(u==0){x.node=-1;x.exit=128;}
                else if(u<0){
                    x.node=0;x.exit=0;
                    x.letters|=U(q.perm[-1-u])<<(8*++x.n);
                    x.full=k;
                }else{
                    x.node=u;x.exit=q.t[u].id;
                }
            }
            v[k]=x;
        }
        d.n=budget.n;
        memcpy(d.base,q.symbol_at,256);
        memcpy(d.list,q.perm,q.selected);
        for(int a=0;a<2;a++)for(int j=0;j<q.cols[a];j++){
            int col=16*a+j;
            for(int k=0;k<=7;k++)d.bank[a*128+16*k+j]=q.memberBank[col];
        }
        for(int b=0;b<d.n;b++){
            int offset[8];memcpy(offset,budget.offset,sizeof offset);
            Pair *s=suffix[b];
            auto limit=budget.bank[b];
            d.words[b][0]=0;
            for(int k=1;k<128;k++){
                auto &x=v[k];
                if(x.full!=k){
                    s[k]=(s[x.full]&0xff00)|x.exit;
                    continue;
                }
                int n=x.n+1,at=offset[n];
                int count=limit[7-(31-__builtin_clz(P(k)))];
                s[k]=Pair((at<<8)|x.exit);
                assert(count+at<=256);
                U tag=x.letters|(U(n)<<56);
                for(int j=0;j<count;j++)d.words[b][at+j]=tag+j;
                offset[n]+=count;
            }
        }
        // Before any hit assume stop. No-hit continuations are patched below.
        for(int a=0;a<2;a++)
            for(int j=0;j<q.cols[a];j++)fill_n(packed[16*a+j],128,Pair(128));
    }
    static void put(Pair *r,const Pair *s,int n,int j){
        if(n==1){r[0]=s[0]+(j<<8);return;}
        if(n==2||n==4){
            if(n==2){
                P x;memcpy(&x,s,4);x+=P(j)*0x01000100U;memcpy(r,&x,4);
            }else{
                U x;memcpy(&x,s,8);x+=U(j)*0x0100010001000100ULL;memcpy(r,&x,8);
            }
            return;
        }
        X off=_mm_set1_epi16(j<<8);
        for(int i=0;i<n;i+=8){
            X x=_mm_load_si128((const X*)(s+i));
            _mm_store_si128((X*)(r+i),_mm_add_epi16(x,off));
        }
    }
    void assemble(const Codes &c,const Frontier &q){
        for(int i=0;i<c.n&&c.len[i]<=q.h;i++){
            int ord=q.ordinal[i];
            if(ord<0)continue;
            int width=c.len[i],code=c.code[i];
            int right=(1<<width)-1-code;
            for(int d=1;d<=min(7,width);d++){
                int k=width-d,h=right>>d;
                int u=c.layer[k]+h;
                auto v=q.t[u];
                // Later members of a column have precisely the same entries.
                if(v.id>=16)continue;
                int column=u?16*(1-(h&1))+v.id:0;
                int n=128>>d;
                int start=(code*n)&127;
                put(packed[column]+start,suffix[q.memberBank[column]]+n,n,ord-v.lo);
            }
        }
        // Each deeper live prefix gives one address from one earlier prefix.
        for(int d=7;d<q.h;d++)for(int j=0;j<c.open[d];j++){
            auto &x=q.t[c.layer[d]+j];
            if(!x.count)continue;
            int u=c.layer[d-7]+(j>>7);
            int col=u?16*(1-((j>>7)&1))+q.t[u].id:0;
            assert(q.t[u].id<16);
            packed[col][127-(j&127)]=x.id;
        }
        memcpy(packed[16],packed[0],sizeof packed[0]);
    }
};
struct alignas(32) Row {
    X next,token;
};
static inline void transpose8(const Pair a[32][128],int first,int key,X out[8]) {
    X x[8],y[8];
    for(int i=0;i<8;i++)x[i]=_mm_load_si128((const X*)&a[first+i][key]);
    for(int i=0;i<8;i+=2){
        y[i]=_mm_unpacklo_epi16(x[i],x[i+1]);
        y[i+1]=_mm_unpackhi_epi16(x[i],x[i+1]);
    }
    for(int i=0;i<8;i+=4)for(int j=0;j<2;j++){
        x[i+j*2]=_mm_unpacklo_epi32(y[i+j],y[i+j+2]);
        x[i+j*2+1]=_mm_unpackhi_epi32(y[i+j],y[i+j+2]);
    }
    for(int i=0;i<4;i++){
        out[2*i]=_mm_unpacklo_epi64(x[i],x[i+4]);
        out[2*i+1]=_mm_unpackhi_epi64(x[i],x[i+4]);
    }
}
struct Compiled {
    Row row[256];
    X lower,upper;
    B counts[256],depth[256];
    int h;
    void place(const Products &p,const Frontier &z,const Distribution &d){
        for(int b=0;b<2;b++)for(int key=0;key<128;key+=8){
            X x[8],y[8];
            transpose8(p.packed,16*b,key,x);
            transpose8(p.packed,16*b+8,key,y);
            for(int j=0;j<8;j++){
                Row &r=row[128*b+key+j];
                X lo=_mm_set1_epi16(255);
                r.next=_mm_packus_epi16(_mm_and_si128(x[j],lo),_mm_and_si128(y[j],lo));
                r.token=_mm_packus_epi16(_mm_srli_epi16(x[j],8),_mm_srli_epi16(y[j],8));
            }
        }
        lower=_mm_loadu_si128((const X*)d.counts);
        upper=_mm_loadu_si128((const X*)(d.counts+16));
        for(int i=0;i<32;i++)fill_n(counts+i*8,8,d.counts[i]);
        memcpy(depth,z.depth,256);h=z.h;
    }
    inline int count(U codes)const{
        X x=_mm_cvtsi64_si128(codes);
        X key=_mm_and_si128(_mm_srli_epi16(x,3),_mm_set1_epi8(15));
        X a=_mm_shuffle_epi8(lower,key),b=_mm_shuffle_epi8(upper,key);
        return _mm_cvtsi128_si32(_mm_sad_epu8(_mm_blendv_epi8(a,b,x),_mm_setzero_si128()));
    }
};
struct Compiler {
    Products products{};
    Frontier tree{};
    Distribution dist;
    int match(const Codes &c,bool single){
        int h=c.width;
        while(h&&(!tree.build(c,h)||!dist.arrange(c,tree,single)))h--;
        if(!h)__builtin_trap();
        return h;
    }
    void make(const Codes &c,Compiled &b,Dictionary &d){
        products.initialize(tree,dist,d);
        products.assemble(c,tree);
        b.place(products,tree,dist);
    }
};
} // namespace actions
