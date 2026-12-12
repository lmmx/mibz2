#pragma once
#include "../untied/canopies.hpp"
namespace central{
using namespace trees2;
using U=uint32_t;
using Q=uint64_t;
struct Multi{};
struct Bad{};
struct Large{};
// An L step contributes its F label. The edits already know their F rows.
inline int repeat(Grammar&g,int a,int n){
    int w=0;
    for(int k=n;k;k>>=1){
        if(k&1)w=g.then(w,a+1);
        if(k>1)a=g.then(a+1,a+1)-1;
    }
    return w;
}
struct Build{
    Grammar g;
    Level x;
    int events=0,written=0,joins=0,n=0,edits=0;
    void load(const Column&c){
        auto sums=diag::counts(c);auto p=diag::project(c,sums);
        if(p.unfinished)throw Bad{};
        edits=p.edits.size();written=p.output;n=c.n;
        int t[257]={},j[257]={};
        for(auto a:p.edits)++t[a.copies+1];
        std::partial_sum(t,t+257,t);
        GraphInput a;a.n=c.n;a.p=c.primary;
        for(auto b:c.runs){
            int f=sums[b.symbol],l=b.source;
            sums[b.symbol]+=b.len;
            auto put=[&](int k,int word){
                if(k){
                    assert(k>0);j[b.symbol+1]++;
                    a.L.push_back(a.e.size());a.e.push_back({f,l,k,word});
                    f+=k;l+=k;
                }
            };
            auto raw=[&](int end){
                if(l<=c.primary&&c.primary<end){
                    put(c.primary-l,b.symbol+1);put(1,b.symbol+1);
                }
                put(end-l,b.symbol+1);
            };
            auto&ix=t[b.symbol];
            int e=f+b.len;
            while(ix<edits&&p.edits[ix].row<e){
                auto q=p.edits[ix++];assert(q.copies==b.symbol&&q.row>=f);
                raw(l+(q.row-f));put(1,repeat(g,q.value,q.copies));
            }
            raw(l+e-f);
            assert(f==e);
        }
        std::partial_sum(j,j+257,j);
        a.F.resize(a.L.size());
        // The word can already be empty. The original bucket determines this order.
        int r=0;
        for(auto b:c.runs)
            while(r<int(a.e.size())&&a.e[r].l<b.source+b.len){a.F[j[b.symbol]++]=r++;}
        assert(r==int(a.e.size()));x.ports(a);
    }
    void reduce(int times){
        for(int k=0;k<times;k++){
            events+=x.arcs();
            Round r(x,g);r.build();
            if(r.z.rings)throw Multi{};
            bool done=x.arcs()==r.y.arcs()||r.y.mass()==1;
            x=std::move(r.y);
            if(done)break;
        }
        joins=g.pairs.size();
    }
};
struct Span{U offset,len;};
struct Order{
    VI widths,in,out,beg;
    vector<Span> words;
    Bytes text;
    int m=0,root=0,decoded=0,segments=0,largest=0;
    void collect(const Build&b){
        const auto&x=b.x;
        assert(x.mp==0&&x.offset==0&&x.v[0].i.size()==1&&x.e[x.in[0]].width==1);
        int n=x.arcs();m=x.mass();
        if(m>65536||n>65536)throw Large{};
        widths.reserve(n);words.resize(n);VI stack;
        for(auto a:x.e)widths.push_back(a.width);
        for(auto v:x.v){
            assert(v.i.l==int(in.size())&&v.o.l==int(out.size()));
            for(int p=v.i.l;p<v.i.r;p++)in.push_back(x.in[p]);
            for(int p=v.o.l;p<v.o.r;p++){
                int id=x.out[p];out.push_back(id);
                U k=text.size();
                b.g.write(x.e[id].word,text,stack);
                b.g.write(v.word,text,stack);
                int len=int(text.size())-k;
                largest=std::max(largest,len);
                decoded+=len*x.e[id].width;
                words[id]={k,U(len)};
            }
            beg.push_back(v.o.r);
        }
        assert(decoded==b.written);
        text.resize(text.size()+32);
    }
};
struct Stats{
    int pairs=0,same=0,one=0;
};
struct Code{
    vector<U> link,aux;
    VI src,dst;
    U seed;
    Stats h;
    void resize(int n,int m){
        src.resize(n);dst.resize(n);link.resize(m);aux.resize(m);
    }
    template<int which,bool audit=false>void publish(const Order&x){
        int n=x.widths.size();
        int a=0,b=0;
        for(int i=0;i<n;i++){
            int u=x.out[i],v=x.in[i];
            src[u]=a;dst[v]=b;
            a+=x.widths[u];b+=x.widths[v];
        }
        assert(a==x.m&&b==a);
        U e=x.in[0];seed=(e<<16)|U(src[e]);
        if constexpr(which==2){
            int j=0,l=0;
            for(int i=0;i<n;i++){
                int y=x.in[i],w=x.widths[y];
                U value=(U(y)<<16)|U(src[y]);
                while(w){
                    int v=x.out[j];
                    int k=std::min(w,x.widths[v]-l);
                    if constexpr(audit){h.pairs++;h.one+=k==1;h.same+=w==x.widths[v]-l;}
                    U*p=link.data()+dst[v]+l;
                    for(int u=0;u<k;u++)p[u]=value+u;
                    l+=k;value+=k;w-=k;
                    if(l==x.widths[v]){l=0;j++;}
                }
            }
            assert(j==n&&!l);
        }else{
            U*p=which==1?aux.data():link.data();
            for(int i=0;i<n;i++){
                int a=x.in[i];
                U val=(U(a)<<16)|U(src[a]);
                U*q=p+dst[a];
                for(int j=0;j<x.widths[a];j++)q[j]=val+j;
            }
            assert(p[0]==seed);
            if constexpr(which==1)
                for(int i=0;i<x.m;i++)link[i]=p[uint16_t(p[i])];
        }
    }
    template<bool square,bool prove=false>int emit(const Order&x,Byte*out)const{
        Byte*o=out;U u=0,v=uint16_t(seed);
        auto spell=[&](U e){
            auto a=x.words[e>>16];
            if constexpr(prove)assert(o-out+a.len<=x.decoded);
            std::memcpy(o,x.text.data()+a.offset,a.len);
            o+=a.len;
        };
        auto check=[&](U ticket){if(!ticket)throw Multi{};};
        if constexpr(square){
            spell(seed);
            int i=1;
            for(;i+1<x.m;i+=2){
                U f=link[u],g=link[v];
                check(v);u=uint16_t(f);check(u);v=uint16_t(g);
                spell(f);spell(g);
            }
            if(i<x.m){
                U e=link[u];check(v);u=uint16_t(e);spell(e);
                if(u)throw Multi{};
            }else if(v)throw Multi{};
        }else{
            for(int i=0;i<x.m;i++){
                if(i)check(u);
                U e=link[u];spell(e);u=uint16_t(e);
            }
            if(u)throw Multi{};
        }
        assert(o-out==x.decoded);
        return int(o-out);
    }
};
} // namespace central
