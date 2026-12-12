#pragma once
#include "../quotient/states.hpp"
#include <immintrin.h>
namespace zero {
using namespace acts;
using U=uint64_t;
using V=__m128i;
struct alignas(16) Lanes {
    Byte value[16]={};
    int get(int x) const {return value[x];}
    V v() const{return _mm_load_si128((const V*)value);}
    void store(V x){_mm_store_si128((V*)value,x);}
    // Given maps this and y, use y after this.
    Lanes then(const Lanes& y)const{
        Lanes a;a.store(_mm_shuffle_epi8(y.v(),v()));return a;
    }
};
static_assert(sizeof(Lanes)==16);
struct Transform {
    Lanes next,mask;
};
struct Basis {
    Shape m;
    vector<int> list,id;
    int root;
    int size()const{return int(list.size());}
    explicit Basis(const Tree& t):m(t),id(m.size(),-1){
        for(int s=0;s<m.size();s++) {
            int i=m.step(s,0,1).end;
            if(id[i]<0){id[i]=size();list.push_back(i);}
        }
        root=id[m.start()];assert(root>=0&&size()<=16);
    }
    // k is the length of a string ending in zero. x lists its bits.
    Transform action(unsigned x,int k) const{
        assert(k>=1&&k<=8&&!(x&1));
        Transform t;
        for(int i=0;i<size();i++) {
            auto y=m.step(list[i],x,k);
            assert(id[y.end]>=0);
            t.next.value[i]=id[y.end];t.mask.value[i]=y.mask;
        }
        return t;
    }
    Lanes crossing(int n)const{
        Lanes t;
        for(int i=0;i<size();i++){
            int j=list[i];
            for(int l=1;l<n;l++)j=m.step(j,1,1).end;
            j=m.step(j,0,1).end;
            t.value[i]=id[j];assert(id[j]>=0);
        }
        return t;
    }
    // The mask is big-endian. Split at every one and the final zero.
    template<class Emit> int longmask(int q,int at,int n,Emit emit)const{
        int j=list[q];
        for(int i=0;i<n;i++) {
            auto a=m.step(j,i+1<n,1);
            if(a.count)emit(at+i+1);
            j=a.end;
        }
        return id[j];
    }
};
inline int key(unsigned x,int width){return (1<<(width-1))|(x>>1);}
struct Tables {
    Basis b;
    Transform tab[256];
    explicit Tables(const Tree& t):b(t){
        for(int w=1;w<=8;w++)for(int x=0;x<1<<w;x+=2)tab[key(x,w)]=b.action(x,w);
    }
};
struct Counters {
    U selectors=0,strings=0,groups=0,blocks=0,bits=0,work=0,scalar=0,
      starts=0,cross=0,splits=0,maxgap=0,big=0,big_mass=0,blanks=0,
      parts=0,joins=0,down=0,masks=0,tracked=0,over=0;
};
struct Part {
    int at,n,k; // k=0 for a long crossing
    Lanes prior,step,out;
};
template<int B> struct Batch {
    Part parts[2*B];
    Lanes nodes[4*B];
    int n=0;
    const Tables& t;
    Counters& a;
    Batch(const Tables& tab,Counters& bill):t(tab),a(bill){}
    void insert(int at,int width,unsigned x){
        auto& p=parts[n++];
        assert(n<=2*B&&width>0&&!(x&1));
        p.at=at;p.n=width;
        if(width<=8){
            p.k=key(x,width);p.step=t.tab[p.k].next;
        }else{
            p.k=0;p.step=t.b.crossing(width);++a.big;a.big_mass+=width;
        }
        ++a.parts;
    }
    // Adjacent aligned bytes contain all the required bits, except when
    // a run of ones crosses one or more entire bytes. No symbol histories.
    int locate(const Block& f,int at,int before){
        ++a.blocks;a.work+=8*B;
        for(int i=0;i<B;i++) {
            unsigned x=f.prefix(at,8);
            unsigned inv=x^255u;
            if(!inv){++a.blanks;at+=8;continue;}
            int tail=__builtin_ctz(inv),end=at+8-tail;
            a.maxgap=std::max(a.maxgap,U(end-before));
            a.cross+=before<at;
            if(end-before<=8){
                insert(before,end-before,f.prefix(before,end-before));
            }else{
                // The gap consists of a single 1*0 and possibly a suffix
                // contained in the current byte. Long runs never need
                // a large variable bit index.
                int h=at+__builtin_clz(inv)-23;
                assert(h>at&&h<=end);
                int w=h-before;
                insert(before,w,w>8?0:(1u<<w)-2);
                if(h<end){insert(h,end-h,f.prefix(h,end-h));++a.splits;}
            }
            before=end;at+=8;
        }
        return before;
    }
    __attribute__((noinline)) void up(int k,int l,int r){
        assert(k>0&&k<4*B&&l<r&&r<=2*B);
        if(r==l+1){nodes[k]=parts[l].step;return;}
        int j=(l+r)/2;up(k*2,l,j);up(k*2+1,j,r);
        nodes[k]=nodes[k*2].then(nodes[k*2+1]);
        ++a.joins;
    }
    __attribute__((noinline)) void down(int k,int l,int r,const Lanes& init){
        assert(k>0&&k<4*B&&l<r&&r<=2*B);
        if(r==l+1){
            auto& p=parts[l];p.prior=init;
            if(p.k){p.out=init.then(t.tab[p.k].mask);++a.masks;}
            return;
        }
        int j=(l+r)/2;
        auto right=init.then(nodes[k*2]);++a.down;
        down(k*2,l,j,init);
        down(k*2+1,j,r,right);
    }
    void compile(){
        if(!n)return;
        up(1,0,n);
        Lanes init;for(int j=0;j<16;j++)init.value[j]=j;
        down(1,0,n,init);
    }
    template<class Emit> int eval(int q,Emit emit){
        for(int i=0;i<n;i++){
            auto& p=parts[i];
            if(!p.k){
                int j=p.prior.get(q);
                int r=t.b.longmask(j,p.at,p.n,emit);assert(r==p.step.get(j));
                continue;
            }
            unsigned m=p.out.get(q);
            while(m){
                int j=31-__builtin_clz(m);emit(p.at+p.n-j);
                m&=~(1u<<j);
            }
        }
        return n?nodes[1].get(q):q;
    }
};
// Checked fixture contract. Learn all symbol boundaries from the start
// bit, header selectors, tables and raw payload. No intermediate starts.
struct Scanner {
    Counters a;
    vector<int> ends,tid;
    template<int B> void run(const Block& b,int initial){
        int at=initial;ends.push_back(at);
        int ns=b.which.size();a.selectors=ns;
        std::map<int,Tables> tables;
        for(int i=0,j;i<ns;i=j){
            j=i+1;while(j<ns&&b.which[i]==b.which[j])++j;
            int id=b.which[i];
            auto& t=tables.try_emplace(id,b.trees[id]).first->second;
            a.strings++;int left=50*(j-i);
            auto& tree=b.trees[id];
            int ew=tree.lengths[tree.end()];unsigned stop=tree.codes[tree.end()];
            bool done=false;
            int pos=at,before=at,q=t.b.root;
            while(left>0){
                assert(pos+8*B+32<=int(8*b.b.size()));
                Batch<B> batch(t,a);
                before=batch.locate(b,pos,before);
                batch.compile();
                pos+=8*B;
                q=batch.eval(q,[&](int p){
                    if(left>0){
                        if(p-ends.back()==ew){
                            ++a.scalar;
                            if(unsigned(b.prefix(ends.back(),ew))==stop)done=true;
                        }
                        ends.push_back(p);tid.push_back(id);--left;
                        if(done)left=0;
                        ++a.starts;
                    }else ++a.over;
                });
            }
            a.bits+=ends.back()-at;
            at=ends.back();
            if(done)break;
        }
        a.groups=tables.size();
        for(auto& kv:tables)a.tracked+=kv.second.b.size();
    }
    // Independent worker. A symbol can be evaluated at any index,
    // using only consecutive ends and the canonical tables.
    void verify(const Block& b)const{
        assert(b.pos==ends&&tid.size()==b.code.size());
        for(int i=0;i<int(tid.size());++i){
            int id=tid[i];assert(id==b.which[i/50]);
            auto& t=b.trees[id];
            int w=ends[i+1]-ends[i];
            auto word=b.prefix(ends[i],w);
            int j=int(word)-t.h.first[w];assert(0<=j&&j<t.h.count[w]);
            int symbol=t.h.syms[t.h.base[w]+j];assert(symbol==b.code[i]);
        }
    }
};
}
