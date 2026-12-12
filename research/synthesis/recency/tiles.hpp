#pragma once
#include "local.hpp"
namespace tiles {
using namespace recency;
using U=uint64_t;
inline int pop(U x){return __builtin_popcountll(x);}
inline int ctz(U x){assert(x);return __builtin_ctzll(x);}
inline U firstbit(U x){return x&-x;}
struct Names {
    alignas(16) Byte slot[16];
    alignas(16) Byte lo[16],hi[16];
    unsigned terminal=0;
    unsigned mask(int j)const{return lo[j]+(hi[j]<<8);}
    // For each event recover its immediate predecessor or input ordinal.
    // Biasing by 16 lets a zero-padded shift suppress earlier tiles.
    template<int K> static inline __m128i unroll(__m128i t,__m128i s) {
        t=_mm_add_epi8(t,_mm_cmpgt_epi8(_mm_slli_si128(s,K),t));
        if constexpr(K==15)return t;else return unroll<K+1>(t,s);
    }
    inline void vector(__m128i r) {
        __m128i b=_mm_set1_epi8(16);
        __m128i t=unroll<1>(_mm_add_epi8(r,b),_mm_add_epi8(r,_mm_set1_epi8(17)));
        auto local=_mm_cmpgt_epi8(b,t);
        auto par=_mm_sub_epi8(_mm_set1_epi8(15),t);
        auto p=_mm_blendv_epi8(_mm_setr_epi8(0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15),par,local);
        auto u=_mm_setr_epi8(1,2,4,8,16,32,64,-128,0,0,0,0,0,0,0,0);
        auto v=_mm_slli_si128(u,8);
        // Distinct predecessors give distinct powers of two, so the
        // two horizontal sums are exact used-position masks.
        auto selected=[&](__m128i z){
            z=_mm_sad_epu8(_mm_and_si128(local,_mm_shuffle_epi8(z,p)),_mm_setzero_si128());
            return _mm_cvtsi128_si32(z)+_mm_extract_epi16(z,4);
        };
        terminal=0xffffu^(selected(u)|(selected(v)<<8));
        for(int k=0;k<4;k++){
            u=_mm_or_si128(u,_mm_shuffle_epi8(u,p));v=_mm_or_si128(v,_mm_shuffle_epi8(v,p));
            p=_mm_shuffle_epi8(p,p);
        }
        _mm_store_si128((__m128i*)slot,_mm_sub_epi8(_mm_shuffle_epi8(t,p),b));
        _mm_store_si128((__m128i*)lo,u);_mm_store_si128((__m128i*)hi,v);
    }
    // Test oracle, also the fallback for a last small tile and deep ranks.
    // The operations use only ranks. Every earlier active slot is undisturbed
    // until its order inside the new block is established.
    void scalar(const Byte* r,int n){
        terminal=0;
        for(int j=0;j<n;j++){
            int t=r[j];
            for(int i=j-1;i>=0;i--)t-=t<=r[i];
            int a=1<<j;
            if(t<0){int i=-1-t;slot[j]=slot[i];a|=mask(i);terminal^=1u<<i;}
            else slot[j]=t;
            lo[j]=a;hi[j]=a>>8;terminal|=1u<<j;
        }
    }
    bool same(const Names&h,int k)const{
        if(terminal!=h.terminal)return false;
        for(int j=0;j<k;j++)if(slot[j]!=h.slot[j]||mask(j)!=h.mask(j))return false;
        return true;
    }
};
struct Tile {
    int l[16],p[16],n=0,m=0,k=0;
    U starts=0,ends=0;
    unsigned heavy=0;
    Names z;
    // Shape before names. Leave a heavy mark to a separate singleton.
    void make(const Byte* ranks,const int* width,int size,bool& simd){
        for(;k<std::min(size,16);k++){
            int w=width[k],a=w<=16?w:0;
            if(m+a>64)break;
            l[k]=n;p[k]=m;n+=w;
            if(a){starts|=U(1)<<m;m+=a;ends|=U(1)<<(m-1);}
            else heavy|=1u<<k;
        }
        assert(k>0);
        simd=false;
        if(k==16){
            auto r=_mm_loadu_si128((const __m128i*)ranks);
            auto deep=_mm_subs_epu8(r,_mm_set1_epi8(110));
            if(_mm_testz_si128(deep,deep)){simd=true;z.vector(r);}
        }
        if(!simd)z.scalar(ranks,k);
    }
    U sites(unsigned g)const{
        U s=_pext_u64(g,~U(heavy));
        return (_pdep_u64(s,ends)<<1)-_pdep_u64(s,starts);
    }
};
struct Cost {
    int tiles=0,events=0,vector=0,tails=0,deep=0,overflow=0,split=0,heavy=0,uses=0,groups=0;
    int fragments=0,posts=0,projections=0,hot=0,cold=0,shifts=0,evict=0,marks=0;
};
struct State {
    int sigma,cursor;
    U live;
    std::array<U,64> ring{};
    vector<U> cold;
    Layout h;
    Cost b;
    explicit State(const Bytes& a):sigma(a.size()),cursor(std::min(sigma,64)),live(low(cursor)){
        for(int i=sigma;i-->cursor;)cold.push_back(U(a[i])<<20);
        for(int i=0;i<cursor;i++)ring[cursor-1-i]=U(a[i])<<20;
    }
    static int byte(U x){return (x>>20)&255;}
    U old(int j)const{return ring[(cursor-1-j)&63];}
    void post(int a,int j,int prior,U mask){
        if(!mask)return;
        auto& u=h.queue[a];
        if(u.empty())u.push_back({0,{},0,{},0,0});
        auto& v=u[0];++b.posts;
        if(v.data.empty()||v.data.back().tile!=j){v.data.push_back({j,prior,mask});++b.fragments;}
        else{assert(!(v.data.back().bits&mask));v.data.back().bits|=mask;}
        v.length+=pop(mask);
    }
    void merge(int a,int origin,int p,U value){
        if(!value)return;
        int k=origin&63;int j=origin>>6;
        U q=value<<k;
        post(a,j,p,q);
        if(k)post(a,j+1,p+pop(q),value>>(64-k));
    }
    template<bool Audit> void advance(const Byte* r,const int*w,int n,int target){
        bool vector;
        Tile z;z.make(r,w,n,vector);
        int k=z.k;
        ++b.tiles;b.events+=k;b.heavy+=pop(z.heavy);
        if(vector)b.vector+=k;else if(k==16)b.deep+=k;else if(n<16)b.tails+=k;else b.overflow+=k;
        if constexpr(Audit){
            Names ref;ref.scalar(r,k);assert(ref.same(z.z,k));
        }
        // The singleton and adjacent sides of a split primary are dealt
        // with by forcing this event into its own call in run().
        bool mark=h.n<=target&&target<h.n+z.n;
        bool breaklong=mark&&k==1&&w[0]>16;
        if(mark)++b.marks;
        if(breaklong)++b.split;
        int left=int(h.g.thick.size());
        int rods=pop(z.heavy);
        if(breaklong)rods=(target>h.n)+(target+1<h.n+z.n);
        h.g.thick.resize(left+rods);
        int d=0,marked=0;
        U erased=0;
        alignas(16) U ready[16];
        for(unsigned rem=z.z.terminal;rem;rem&=rem-1){
            int i=ctz(rem),x=z.z.slot[i];
            U handle=x<64?_pdep_u64(U(1)<<x,live):0;
            U val;
            if(handle){++b.hot;val=old(ctz(handle));erased|=handle;}
            else{
                ++b.cold;
                int j=sigma-1-x;
                for(unsigned s=marked;s;s&=s-1)j-=z.z.slot[ctz(s)]>x;
                marked|=1u<<i;
                val=cold.at(j);
                b.shifts+=int(cold.size())-j-1;
                cold.erase(cold.begin()+j);
            }
            int a=byte(val),count=val&0xfffff,thin=val>>28;
            unsigned g=z.z.mask(i);
            U sites=z.sites(g);
            int extra=0;
            if(breaklong){
                int skip=target-h.n;
                if(skip)h.g.thick[left++]={h.n,count,skip,a};
                if(skip+1<w[0])h.g.thick[left]={target+1,count+skip+1,w[0]-skip-1,a};
                h.root=h.m;extra=w[0]-1;sites=1;
            }else{
                for(unsigned q=g&z.heavy;q;q&=q-1){
                    int s=ctz(q),v=pop(z.heavy&((1u<<s)-1));
                    int f=count+pop(sites&low(z.p[s]))+extra;
                    h.g.thick[left+v]={h.n+z.l[s],f,w[s],a};extra+=w[s];
                }
                if(mark)for(unsigned q=g;q;q&=q-1){
                    int s=ctz(q);
                    if(target>=h.n+z.l[s]&&target<h.n+z.l[s]+w[s]){
                        assert(w[s]<=16);h.root=h.m+z.p[s]+target-h.n-z.l[s];
                    }
                }
            }
            if constexpr(Audit){
                if(!breaklong){
                    U v=0;
                    for(int j=0;j<k;j++)if((g>>j&1)&&w[j]<=16)v|=low(w[j])<<z.p[j];
                    assert(v==sites);
                }
            }
            ++b.uses;b.groups+=!!sites;b.projections+=pop(sites);
            merge(a,h.m,thin,sites);
            ready[d++]=val+pop(sites)+extra+(U(pop(sites))<<28);
        }
        live^=erased;
        for(U a=live>>(64-d);a;){
            int i=63-__builtin_clzll(a);a^=U(1)<<i;
            cold.push_back(old(64-d+i));++b.evict;
        }
        for(int i=0;i<d;i++)ring[(cursor++)&63]=ready[i];
        live=(live<<d)|low(d);
        assert(pop(live)+int(cold.size())==sigma);
        h.n+=z.n;h.m+=z.m+breaklong;
    }
    template<bool Audit=false> void run(const Raw& a,int target){
        int n=a.rank.size();
        while(b.events<n){
            int i=b.events;
            int k=std::min(n-i,16);
            // Look ahead through widths up to the primary. If a heavy
            // event contains it, end the packet before that event.
            if(h.n<=target){
                int x=h.n;
                for(int j=0;j<k;j++){
                    int w=a.width[i+j];x+=w;
                    if(x>target){if(w>16)k=j?j:1;break;}
                }
            }
            advance<Audit>(a.rank.data()+i,a.width.data()+i,k,target);
        }
        auto finish=[&](U z){
            int a=byte(z);h.counts[a]=z&0xfffff;h.at[a+1]=z>>28;
        };
        for(U z:cold)finish(z);
        for(U u=live;u;u&=u-1)finish(old(ctz(u)));
        seal(a.n);
    }
    void seal(int n){
        int sum=0;
        for(int i=0;i<256;i++){
            int t=h.counts[i];h.counts[i]=sum;sum+=t;
            h.at[i+1]+=h.at[i];
        }
        h.counts[256]=sum;
        assert(b.marks==1&&h.root>=0&&h.m==b.projections&&sum==h.n&&h.n==n&&h.at.back()==h.m);
        for(int i=0;i<h.m;i+=64)h.origin.push_back(i);
        h.origin.push_back(h.m);
        auto& g=h.g;g.n=h.n;g.ports=h.m;
        Cuts cut{};
        for(auto& v:g.thick){v.f+=h.counts[v.a];++cut[v.a+1];}
        std::partial_sum(cut.begin(),cut.end(),cut.begin());
        g.order.resize(g.thick.size());
        for(int i=0;i<int(g.thick.size());i++)g.order[cut[g.thick[i].a]++]=i;
        for(int side:{0,1}){
            int x=0;
            for(int i=0;i<int(g.thick.size());i++){
                auto s=g.thick[side?g.order[i]:i];
                int l=side?s.f:s.l;
                assert(l>=x);
                if(l>x)g.gap[side].push_back({x,l-x});
                x=l+s.w;
            }
            if(x<h.n)g.gap[side].push_back({x,h.n-x});
        }
    }
};
}
