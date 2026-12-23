#include "split.hpp"
#include <chrono>
#include <cstring>
#include <fstream>
#include <immintrin.h>
#include <iostream>
#include <numeric>
#include <optional>
#include <string>

using Result = std::optional<Bytes>;

R crc(const Bytes &b) {
    static const auto table=[] {
        Table<R> t{};
        for (R i=0;i<256;++i) {
            R w=i<<24;
            for (int k=0;k<8;++k) w=(w<<1)^((w>>31)*0x04c11db7u);
            t[i]=w;
        }
        return t;
    }();
    R c=~R(0);
    for (B a:b) c=(c<<8)^table[(c>>24)^a];
    return ~c;
}
Result scalar(const Bytes &t) {
    Bytes b;
    b.reserve(t.size());
    for (R i=0;i<t.size();) {
        B a=t[i++];
        if (i+2<t.size() && t[i]==a && t[i+1]==a && t[i+2]==a) {
            i+=3;
            if (i==t.size()) return {};
            b.insert(b.end(),4+t[i++],a);
        } else b.push_back(a);
    }
    return b;
}

// A plain AVX2 quartet detection control on the *ordered* encoded text.
// On isolated blocks candidate positions coincide with greedy starts.
__attribute__((noinline)) R scan(const Bytes &t) {
    R i=0, hits=0;
    auto load=[&](R x){return _mm256_loadu_si256(
        reinterpret_cast<const __m256i*>(t.data()+x));};
    for (;i+35<=t.size();i+=32) {
        auto a=load(i);
        auto same=_mm256_and_si256(_mm256_cmpeq_epi8(a,load(i+1)),
                                   _mm256_cmpeq_epi8(a,load(i+2)));
        same=_mm256_and_si256(same,_mm256_cmpeq_epi8(a,load(i+3)));
        hits+=__builtin_popcount(_mm256_movemask_epi8(same));
    }
    for (;i+3<t.size();++i)
        hits+=t[i]==t[i+1] && t[i]==t[i+2] && t[i]==t[i+3];
    return hits;
}

using Clock=std::chrono::steady_clock;
template<class F> long measure(F f) {
    auto start=Clock::now();
    bool ok=f();
    asm volatile("" : : "r"(ok) : "memory");
    auto end=Clock::now();
    assert(ok);
    return std::chrono::duration_cast<std::chrono::nanoseconds>(end-start).count();
}

struct Totals {
    R marks=0, isolated=0, rejects=0, repeated=0, clipped=0, wraps=0;
} totals;

// Dense oracle only. Constructor consumes the separate Split object.
void check(const Bytes &l,R p,bool tiny=true,R id=0,bool open=false,
           R stored=0,R length=0,bool bench=false) {
    R n=l.size();
    assert(n>0 && p<n && n<=900000);
    std::vector<R> psi(n);
    std::iota(psi.begin(),psi.end(),0);
    std::stable_sort(psi.begin(),psi.end(),[&](R x,R y){return l[x]<l[y];});
    Bytes f(n),t(n),keep(n,1);
    for (R i=0;i<n;++i) f[i]=l[psi[i]];
    R x=p, period=n;
    for (R i=0;i<n;++i) {
        t[i]=f[x];
        x=psi[x];
        if (x==p && period==n) period=i+1;
    }
    auto ref=scalar(t);
    if (!tiny) assert(ref && ref->size()==length && crc(*ref)==stored);
    Split s(l,p);
    Index<true> idx(s);
    bool ok=idx.construct();
    Stats st=idx.stats;
    // Compare all cyclic candidates and the separation test independently.
    bool iso=true;
    R starts=0;
    auto quartet=[&](R u) {
        B a=f[u];
        for (int j=0;j<3;++j) if (f[u=psi[u]]!=a) return false;
        return true;
    };
    for (R i=0;i<n;++i) {
        B a=f[i];
        bool q=quartet(i);
        assert(q==(idx.lo[a]<=i && i<idx.hi[a]));
        if (q) {
            ++starts;
            R y=i;
            for (int j=1;j<=4;++j) if (quartet(y=psi[y])) iso=false;
        }
    }
    assert(iso==ok);
    // Check all rank and select coordinates on tiny inputs and a fixed
    // stride on the corpus. All queried outputs are also checked above.
    for (R i=0;i<n;i+=tiny?1:97) {
        assert(idx.select(f[i],i-s.c[f[i]])==psi[i]);
        assert(idx.rank(f[i],psi[i])==i-s.c[f[i]]);
    }
    for (auto u:s.strips) std::fill(keep.begin()+u.x,keep.begin()+u.x+u.width,0);
    assert(keep[p] && std::count(keep.begin(),keep.end(),1)==s.m);
    Result got;
    R thick=0, empty=0, bytes=0, changed=0;
    if (ok) {
        assert(idx.edits.size()==starts);
        std::vector<int> edit(n,-1);
        for (auto e:idx.edits) {
            assert(edit[e.row]==-1 && f[e.row]==e.count);
            edit[e.row]=e.from;
            thick+=!keep[e.row];
            empty+=!e.count;
            bytes+=e.count;
            changed+=e.count!=1 || e.from!=e.count;
        }
        // Verify the exact 4-step shift as a row identity on every cycle.
        for (R i=0;i<n;++i) if (quartet(i))
            assert(edit[psi[psi[psi[psi[i]]]]]==f[i]);
        // Full first-return consumer with encoded-length truncation.
        // The dense bitset and labels are a reference, never priced as free.
        Bytes out;
        out.reserve(n);
        x=p;
        R k=0;
        while (k<n) {
            assert(keep[x]);
            do {
                if (k>=4 && edit[x]>=0) out.insert(out.end(),f[x],B(edit[x]));
                else out.push_back(f[x]);
                x=psi[x];
                ++k;
            } while (k<n && !keep[x]);
        }
        if (n<4 || edit[x]<0) got=std::move(out);
    } else got=scalar(t);
    assert(got==ref);
    if (got) {
        R c=crc(*got);
        assert(c==crc(*ref));
        if (!tiny) assert(c==stored && c!=(stored^1u));
    }
    if (tiny) {
        ++totals.marks;
        totals.isolated+=iso;
        totals.rejects+=iso && !ref;
        totals.repeated+=iso && period<n;
        totals.clipped+=iso && n%period!=0;
        totals.wraps+=iso && starts>scan(t);
        return;
    }
    std::cout<<id<<' '<<open<<' '<<n<<' '<<length<<' '<<s.m<<' '<<s.strips.size()
             <<' '<<s.pages.size()<<' '<<iso<<' '<<starts<<' '<<thick<<' '<<empty
             <<' '<<bytes<<' '<<changed<<' '<<st.ranks<<' '<<st.selects
             <<' '<<st.buckets<<' '<<st.probes;
    if (bench && open && iso) {
        Index<false> paid(s);
        R hits=scan(t);
        assert(paid.construct() && paid.edits.size()==starts);
        for (int k=0;k<7;++k) {
            auto a=[&]{return measure([&]{return paid.construct() && paid.edits.size()==starts;});};
            auto b=[&]{return measure([&]{return scan(t)==hits;});};
            long acq,control;
            if ((k+id)%2==0) {acq=a(); control=b();}
            else {control=b(); acq=a();}
            std::cout<<' '<<acq<<' '<<control;
        }
    }
    std::cout<<'\n';
}

void from_text(Bytes t) {
    std::vector<R> order(t.size());
    std::iota(order.begin(),order.end(),0);
    auto at=[&](R i){return t[i%t.size()];};
    std::stable_sort(order.begin(),order.end(),[&](R i,R j){
        for (R k=0;k<t.size();++k) if (at(i+k)!=at(j+k)) return at(i+k)<at(j+k);
        return false;
    });
    Bytes l;
    for (R i:order) l.push_back(at(i+t.size()-1));
    for (R i=0;i<t.size();++i) check(l,i);
}
int main(int argc,char **argv) {
    if (argc==1) {
        from_text({97,97,97,97,2,98});
        from_text({97,97,97,97,0,98,97,97,97,97,0,98});
        from_text({97,97,97,97,255,98});
        from_text({97,97,97,97,98,98,98,98,1});
        from_text({97,97,97,97,97,0});
        check({97,98},0);
        check({97,98},1);
        for (R width:{16,17,127,128,2048,65538}) {
            Bytes l(width,0);
            l.push_back(1);
            for (R p:{0u,width/2,width}) check(l,p);
        }
        for (R alphabet:{2,3}) {
            R words=1;
            for (R n=1;n<=(alphabet==2?10:7);++n) {
                words*=alphabet;
                for (R v=0;v<words;++v) {
                    Bytes l(n);
                    R u=v;
                    for (B &a:l) {a=u%alphabet; u/=alphabet;}
                    for (R p=0;p<n;++p) check(l,p);
                }
            }
        }
        std::cout<<"marks "<<totals.marks<<" isolated "<<totals.isolated
                 <<" isolated_unfinished "<<totals.rejects
                 <<" short_cycle "<<totals.repeated<<" partial_lap "<<totals.clipped
                 <<" cyclic_excess "<<totals.wraps<<'\n';
        return 0;
    }
    std::ifstream input(argv[1],std::ios::binary);
    assert(input);
    std::cout<<"block open n out m strips pages iso starts thick empty repeat changed rank select bucket probes";
    if (argc>2) for (int k=0;k<7;++k) std::cout<<" acq"<<k<<" scan"<<k;
    std::cout<<'\n';
    R h[6],i=0;
    while (input.read(reinterpret_cast<char*>(h),sizeof h)) {
        assert(h[0]==i++ && h[2]<=900000);
        Bytes l(h[2]);
        input.read(reinterpret_cast<char*>(l.data()),l.size());
        assert(input);
        check(l,h[1],false,h[0],h[4],h[3],h[5],argc>2);
    }
    assert(i==431);
}
