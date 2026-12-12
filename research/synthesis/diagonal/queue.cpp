#include "test.hpp"
#include <tuple>
using namespace diag;
using U=uint32_t;
struct Strip {
    // 3 words for an L-ordered strip. First coordinate in L, first in F,
    // width, compressed L rank at the strip, byte. 88 of 96 bits.
    U a,b,c;
    static constexpr U mask=(1<<20)-1;
    Strip(U l,U f,U w,U q,U v):a(l|(q<<20)),b(f|((q>>12)<<20)),c(w|(v<<20)){}
    U l()const{return a&mask;}
    U f()const{return b&mask;}
    U q()const{return (a>>20)|(((b>>20)&255)<<12);}
    U w()const{return c&mask;}
    U v()const{return c>>20;}
    // High 4 bits of the queue occurrence number. The other 16 go with the index.
    void put(U k){b=(b&0xfffffff)|((k>>16)<<28);}
    U get(U ord)const{return ((b>>28)<<16)|(ord>>16);}
};
static_assert(sizeof(Strip)==12);
struct Store {
    vector<Strip> a;
    vector<U> ord;
    std::array<vector<U>,256> qs;
    Cuts c{},start{};
    int lp=0,fp=0,qp=0,nr=0,ns=0;
    explicit Store(const Column& col) {
        c=counts(col);
        int m=0;
        for (auto t:col.runs) {
            auto piece=[&](int k,int w,bool large){
                if (!w)return;
                if (large) {
                    a.emplace_back(t.source+k,t.dest+k,w,m,t.symbol);
                    ++start[t.symbol+1];
                } else {
                    for (int j=0;j<w;++j) qs[t.symbol].push_back(m++);
                }
            };
            int h=col.primary-t.source;
            if (t.len<=16 || h<0 || h>=t.len) piece(0,t.len,t.len>16);
            else {piece(0,h,true);piece(h,1,false);piece(h+1,t.len-h-1,true);}
        }
        assert(a.size()<=65536);
        std::partial_sum(start.begin(),start.end(),start.begin());
        auto put=start;
        ord.resize(a.size());
        Cuts previous{};
        for (U i=0;i<a.size();++i) {
            Strip& x=a[i];
            U h=x.v(),k=x.f()-c[h]-previous[h];
            x.put(k);
            ord[put[h]++]=i|(k<<16);
            assert(k<=qs[h].size() && x.get(i|(k<<16))==k);
            previous[h]+=x.w();
        }
    }
    template<class Test> int prefix(int l,int r,Test test) {
        while (l<r) {
            int m=(l+r)>>1;
            if (test(m)) l=m+1; else r=m;
        }
        return l;
    }
    int rank(int v,U x) {
        ++nr;
        if (x==0)return 0;
        if (x==U(c.back()))return c[v+1]-c[v];
        int i=prefix(0,a.size(),[&](int j){++lp;return a[j].l()<x;});
        U q=x;
        if (i) {
            auto z=a[i-1];++lp;
            q=z.q()+std::max(0,int(x)-int(z.l()+z.w()));
            if (z.v()==U(v) && x<=z.l()+z.w())return z.f()-c[v]+x-z.l();
        }
        int j=prefix(start[v],start[v+1],[&](int k){++fp;return a[ord[k]&65535].l()<x;});
        U thick=0;
        if (j!=start[v]) {
            ++fp;
            auto z=a[ord[j-1]&65535];
            thick=z.f()-c[v]-z.get(ord[j-1])+z.w();
        }
        return thick+prefix(0,qs[v].size(),[&](int k){++qp;return qs[v][k]<q;});
    }
    U psi(int v,U x) {
        ++ns;
        int j=prefix(start[v],start[v+1],[&](int k){++fp;return a[ord[k]&65535].f()<=x;});
        U k=x-c[v];
        if(j!=start[v]){
            ++fp;
            U code=ord[j-1];auto z=a[code&65535];
            if(x<z.f()+z.w())return z.l()+x-z.f();
            k=z.get(code)+x-z.f()-z.w();
        }
        ++qp;
        U q=qs[v].at(k);
        int i=prefix(0,a.size(),[&](int u){++lp;return a[u].q()<=q;});
        if(!i)return q;
        ++lp;
        auto z=a[i-1];
        return z.l()+z.w()+q-z.q();
    }
};
using Path=std::array<U,5>;
void examine(const Column& c,int block) {
    Store z(c);
    vector<Path> got,want;
    if(c.n>=4)for(int a=0;a<256;++a) {
        int l=z.c[a],h=z.c[a+1];
        for(int j=1;j<4 && h>l;++j) {
            l=z.c[a]+z.rank(a,l);h=z.c[a]+z.rank(a,h);
        }
        for(int x=l;x<h;++x){
            Path u{U(x)};
            for(int k=1;k<=4;++k)u[k]=z.psi(a,u[k-1]);
            got.push_back(u);
        }
    }
    // Separate projector using the ordered diagonal and raw runs, never
    // available to Store queries. Check all vertices before any seam filtering.
    int lp=z.lp,fp=z.fp,qp=z.qp;
    if(c.n>=4) {
        vector<Track> d;
        for(auto t:c.runs){
            int l=std::max(t.source,z.c[t.symbol]),h=std::min(t.source+t.len,z.c[t.symbol+1]);
            if(l<h)d.push_back({{t.dest+l-t.source,l,0,0},h-l});
        }
        auto four=extend(extend(d,d,1),d,2);
        Cuts cur{};
        for(auto t:four)++cur[std::upper_bound(z.c.begin(),z.c.end(),t.r[3])-z.c.begin()];
        std::partial_sum(cur.begin(),cur.end(),cur.begin());
        for(auto r:c.runs){
            int& j=cur[r.symbol];
            while (j<int(four.size()) && four[j].r[3]<r.dest+r.len) {
                auto& q=four[j];
                for(int y=std::max(q.r[3],r.dest);y<std::min(r.dest+r.len,q.r[3]+q.w);++y){
                    Path t{};
                    for(int k=0;k<4;++k)t[k]=q.r[k]+y-q.r[3];
                    t[4]=r.source+y-r.dest;
                    want.push_back(t);
                }
                if(q.r[3]+q.w>r.dest+r.len)break;
                ++j;
            }
        }
        std::sort(want.begin(),want.end());
    }
    assert(want==got);
    if (block<0) {
        Dense ref(c);
        for(int v=0;v<256;++v) if(z.c[v+1]>z.c[v]){
            vector<int> l(c.n);
            for(auto r:c.runs)std::fill(l.begin()+r.source,l.begin()+r.source+r.len,r.symbol);
            for(int i=0;i<=c.n;++i)assert(z.rank(v,i)==std::count(l.begin(),l.begin()+i,v));
            for(int i=z.c[v];i<z.c[v+1];++i)assert(int(z.psi(v,i))==ref.psi[i]);
        }
    } else {
        int m=0,chunks=0;
        for(auto& q:z.qs){m+=q.size();chunks+=(q.size()+1007)/1008;}
        std::cout<<block<<','<<c.n<<','<<c.runs.size()<<','<<z.a.size()<<','<<m<<','<<chunks<<','<<got.size()<<','<<z.nr<<','<<z.ns<<','<<lp<<','<<fp<<','<<qp<<'\n';
    }
}
int main(int argc,char** argv) {
    synthetic([](const Column& c){examine(c,-1);});
    for(int k:{16,17,18,128,255,300,1025,65539}){
        Bytes l(k,1);l.push_back(0);l.insert(l.end(),k,2);l.push_back(1);
        // Large sparse controls for rank/select with equal compressed boundaries.
        for (int p:{0,k/2,k,k+1,2*k+1}) {
            auto c=from(l,p);Store s(c);Dense ref(c);
            for(int v=0;v<=2;++v){
                for(int x=s.c[v];x<s.c[v+1];++x) assert(s.psi(v,x)==U(ref.psi[x]));
                int n=0;
                for(int x=0;x<=c.n;++x){assert(s.rank(v,x)==n);if(x<c.n)n+=l[x]==v;}
            }
        }
    }
    std::cout<<"block,n,r,thick,short,chunks,quartets,rank,select,physical,ordered,queue\n";
    for(int i=0;i<431 && argc==2;++i)examine(read(stem(argv[1],i)),i);
}
