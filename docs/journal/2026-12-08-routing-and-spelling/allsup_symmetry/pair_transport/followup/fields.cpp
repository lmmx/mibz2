// Standalone verifier for fields.md. Tested with C++17. No external packages.
// g++ -O3 -std=c++17 -Wall -Wextra -pedantic fields.cpp -o fields
// ./fields --self-test
// ./fields block-*.L > fields.csv
// Input files are raw, nonempty bzip2-sized BWT last columns.
// Defects and repair ranks are computed BEFORE adding a primary cut.
// Strip/phase and permutation-repair routines use the same convention as pairs.cpp.
#include <algorithm>
#include <array>
#include <map>
#include <fstream>
#include <iostream>
#include <iterator>
#include <numeric>
#include <stdexcept>
#include <string>
#include <vector>
using namespace std;
using V = vector<int>;
void check_at(bool ok,int line) { if (!ok) throw runtime_error("invariant failed at line "+to_string(line)); }
#define check(ok) check_at((ok),__LINE__)

struct Strip { int start, image, length; };
struct Arc { int u,v,x,y,w; };
struct Column {
    int n;
    V p;
    vector<Strip> initial;
    explicit Column(const string& L):n(int(L.size())),p(n) {
        check(n>0);
        array<int,257> count{};
        for(unsigned char c:L) ++count[c+1];
        partial_sum(count.begin(),count.end(),count.begin());
        for(int i=0,j;i<n;i=j) {
            for(j=i+1;j<n && L[i]==L[j];++j) {}
            int& a=count[(unsigned char)L[i]];
            initial.push_back({a,i,j-i});
            for(int k=i;k<j;++k) p[a++]=k;
        }
        sort(initial.begin(),initial.end(),[](auto a,auto b){return a.start<b.start;});
    }
};
// Overlay in image order. The only coordinates used in this part are strip records.
vector<Arc> overlay(const vector<Strip>& s) {
    V order(s.size());
    iota(order.begin(),order.end(),0);
    sort(order.begin(),order.end(),[&](int i,int j){return s[i].image<s[j].image;});
    vector<Arc> out;
    int v=0;
    for(int u:order) {
        auto a=s[u];
        for(int x=a.start,y=a.image;y<a.image+a.length;) {
            auto b=s[v];
            int w=min(a.image+a.length,b.start+b.length)-y;
            check(w>0);
            out.push_back({u,v,x,y,w});
            x+=w;y+=w;
            if(y==b.start+b.length) ++v;
        }
    }
    return out;
}
vector<Strip> refine(const vector<Arc>& edges) {
    vector<Strip> s;
    for(auto e:edges) s.push_back({e.x,e.y,e.w});
    sort(s.begin(),s.end(),[](auto a,auto b){return a.start<b.start;});
    return s;
}
struct Parity {
    V par,h,d;
    Parity(int n):par(n),h(n),d(n){ iota(par.begin(),par.end(),0); }
    int root(int i) {
        if(par[i]==i) return i;
        int j=par[i]; par[i]=root(j); d[i]^=d[j]; return par[i];
    }
    bool join(int i,int j,int b) {
        int a=root(i),c=root(j);
        if(a==c) return false;
        if(h[a]<h[c]) swap(a,c);
        par[c]=a; d[c]=b^d[i]^d[j];
        if(h[a]==h[c]) ++h[a];
        return true;
    }
};
// Phases are absolute coordinates modulo 2. No forced removal of the mark's arc.
V phases(const vector<Strip>& s,vector<Arc> e,string policy,int& chords,int& active) {
    V h(s.size());
    if(policy=="zero") return h;
    if(policy=="left") {
        for(size_t i=0;i<s.size();++i) h[i]=s[i].start&1;
        return h;
    }
    if(policy=="wide") e.erase(remove_if(e.begin(),e.end(),[](auto a){return a.w<2;}),e.end());
    if(policy=="forest" || policy=="wide")
        stable_sort(e.begin(),e.end(),[](auto a,auto b){return a.w>b.w;});
    Parity d(int(s.size()));
    for(auto a:e) if(policy=="forest" || a.w>=2)
    {
        ++active;
        if(!d.join(a.u,a.v,(a.x^a.y)&1)) chords+=a.w;
    }
    for(int i=0;i<(int)s.size();++i) {d.root(i);h[i]=d.d[i];}
    return h;
}
// Each maximal XOR path has v vertices. Match internal source and target
// pairs greedily in their common coordinate order. Keep their shared vertex.
V repair(const V& s,const V& t) {
    int n=int(t.size());
    V h(n,-1),sf,tf,sp,tp;
    for(int i=0;i<n;) {
        if(t[i]==s[i]) {h[i]=i;++i;continue;}
        int j=i;
        while(j+1<n && (s[j]==j+1 || t[j]==j+1)) ++j;
        check(j>i);
        bool firstS=s[i]==i+1;
        for(int k=i+1;k<j;k+=2) {
            h[k]=k;
            if(firstS) h[k-1]=k+1;
            else h[k+1]=k-1;
        }
        if((j-i+1)%2) {
            if(firstS) h[j]=i; else h[i]=j;
        } else if(firstS) {
            sp.push_back(j-1); tf.push_back(i); tf.push_back(j);
        } else {
            tp.push_back(j-1); sf.push_back(i); sf.push_back(j);
        }
        i=j+1;
    }
    check(sf.size()==tf.size() && sp.size()==tp.size());
    for(size_t i=0;i<sf.size();++i) h[sf[i]]=tf[i];
    for(size_t i=0;i<sp.size();++i) {h[sp[i]]=tp[i];h[sp[i]+1]=tp[i]+1;}
    return h;
}

// rank(Q-I) = n - cycles(Q) for a permutation Q over every field.
int permutation_rank(const V& a) {
    int n=int(a.size()),r=n;
    V seen(n);
    for(int i=0;i<n;++i) if(!seen[i]) {
        --r;
        int j=i;
        do {check(!seen[j]);seen[j]=1;j=a[j];} while(j!=i);
    }
    return r;
}

// Eliminate modulo a prime without division. Only used for the small tests.
int matrix_rank(vector<V> a,int p) {
    int n=int(a.size()),r=0;
    for(int j=0;j<n && r<n;++j) {
        int i=r;
        while(i<n && a[i][j]%p==0) ++i;
        if(i==n) continue;
        swap(a[i],a[r]);
        for(int k=r+1;k<n;++k) {
            int z=a[k][j];
            for(int l=j;l<n;++l) a[k][l]=(a[k][l]*a[r][j]-a[r][l]*z)%p;
        }
        ++r;
    }
    return r;
}
struct Proof {int bad=0,odd=0,even=0,hamming=0,r2=0,rOdd=0;};

// Verify the odd-characteristic construction over GF(257) directly on small cases.
void dense_check(const V& s,const V& t,const V& h0,const V& u,const V& v,int expected) {
    int n=int(s.size());
    vector<V> twice(n,V(n));
    V inv(n);
    for(int i=0;i<n;++i) {twice[h0[i]][i]=2;inv[h0[i]]=i;}
    for(int i=0;i<int(u.size());i+=2) {
        int x[]={u[i],u[i+1],v[i],v[i+1]},z[]={1,-1,-1,1};
        for(int a=0;a<4;++a) for(int b=0;b<4;++b)
            twice[x[a]][inv[x[b]]]-=z[a]*z[b];
    }
    for(int i=0;i<n;++i) for(int j=0;j<n;++j)
        check(twice[i][s[j]]==twice[t[i]][j]);
    check(matrix_rank(twice,257)==n);
    for(int i=0;i<n;++i) twice[i][i]-=2;
    check(matrix_rank(twice,257)==expected);
}

// Enumerate all H, including singular ones, for the smallest sizes.
int brute(const V& s,const V& t,int p) {
    int n=int(s.size()),limit=1,best=n;
    for(int i=0;i<n*n;++i) limit*=p;
    vector<V> h(n,V(n));
    for(int k=0;k<limit;++k) {
        int digits=k;
        for(auto& row:h) for(auto& x:row) {x=digits%p;digits/=p;}
        bool ok=true;
        for(int i=0;i<n && ok;++i) for(int j=0;j<n && ok;++j)
            ok=(h[i][s[j]]==h[t[i]][j]);
        if(!ok) continue;
        for(int i=0;i<n;++i) --h[i][i];
        best=min(best,matrix_rank(h,p));
    }
    return best;
}
Proof checkmatch(const V& s,const V& t,bool small) {
    int n=int(s.size());
    V h0(n),u,v;
    iota(h0.begin(),h0.end(),0);
    auto h=repair(s,t);
    Proof a;
    for(int i=0;i<n;) {
        if(s[i]==t[i]) {++i;continue;}
        int j=i;
        while(j+1<n && (s[j]==j+1 || t[j]==j+1)) ++j;
        int m=j-i+1;
        check(m>=2);
        a.bad+=m;
        if(m%2) {
            ++a.odd;
            for(int k=i;k<=j;++k) h0[k]=h[k];
        } else {
            ++a.even;
            bool src=s[i]==i+1;
            // On an S-heavy path rotate even vertices forward, else backward.
            for(int k=0;k<m;k+=2) h0[i+k]=i+(k+(src?2:m-2))%m;
            auto& y=src?u:v;
            y.push_back(src?i:j-1);y.push_back(j);
        }
        i=j+1;
    }
    V sh(n);
    for(int i=0;i<n;++i) {
        sh[h0[i]]=h0[s[i]];
        check(t[h[i]]==h[s[i]]);
        a.hamming+=i!=h[i];
    }
    check(u.size()==v.size());
    for(int i=0;i<int(u.size());i+=2) {
        int aa=u[i],bb=u[i+1],cc=v[i],dd=v[i+1];
        check(sh[aa]==bb && sh[bb]==aa && sh[cc]==cc && sh[dd]==dd);
        // Entrywise verification of (2R) S' = T (2R) on these four rows.
        int p[]={aa,bb,cc,dd},z[]={1,-1,-1,1};
        for(int x=0;x<4;++x) for(int y=0;y<4;++y) {
            int bs=x<2?(x^1):x,bt=y<2?y:(y^1);
            check((2*(bs==y)-z[bs]*z[y])==(2*(bt==x)-z[bt]*z[x]));
        }
        for(int k=0;k<4;++k) check(t[p[k]]==p[k<2?k:(k^1)]);
        sh[aa]=aa;sh[bb]=bb;sh[cc]=dd;sh[dd]=cc;
    }
    check(sh==t);
    a.r2=permutation_rank(h);
    // The sum of ranks bounds the product's distance from I. The
    // commutator bound proves it is exact, independently of field size.
    a.rOdd=permutation_rank(h0)+a.even/2;
    check(2*a.rOdd==a.bad-a.even-a.odd);
    check(a.r2==a.rOdd+a.even/2);
    check(a.r2==a.hamming-a.even-a.odd);
    if(small) {
        dense_check(s,t,h0,u,v,a.rOdd);
        if(n<=4) check(brute(s,t,2)==a.r2);
        if(n<=3) check(brute(s,t,3)==a.rOdd);
    }
    return a;
}
void self_test() {
    int tests=0;
    for(int n=1;n<=12;++n) {
        vector<vector<V>> mats(n);
        for(int i=0;i<(1<<(n-1));++i) if((i&(i<<1))==0) {
            V m(n);iota(m.begin(),m.end(),0);
            int k=0;
            for(int j=0;j<n-1;++j) if((i>>j)&1) {swap(m[j],m[j+1]);++k;}
            mats[k].push_back(m);
        }
        for(auto& a:mats) for(auto& s:a) for(auto& t:a) {checkmatch(s,t,true);++tests;}
    }
    cout<<tests<<" ordered pairs of equal-size adjacent matchings passed\n";
}
int main(int argc,char**argv) {
    if(argc==2 && string(argv[1])=="--self-test") {self_test();return 0;}
    if(argc==1) {cerr<<"fields --self-test OR fields block-*.L\n";return 2;}
    cout<<"block,depth,noncommuting,odd_paths,even_paths,hamming,rank_char2,rank_char_odd\n";
    for(int i=1;i<argc;++i) {
        ifstream f(argv[i],ios::binary);
        check(bool(f));
        string l(istreambuf_iterator<char>(f),{});
        Column c(l);
        auto q=c.initial;
        for(int depth=1;depth<=7;++depth) {
            auto e=overlay(q);
            int cc=0,ac=0;
            if(depth==1||depth==2||depth==3||depth==7) {
                auto hh=phases(q,e,"wide",cc,ac);
                V t(c.n),s(c.n);
                iota(t.begin(),t.end(),0);
                for(int k=0;k<int(q.size());++k) {
                    auto [lo,b,w]=q[k];
                    for(int j=lo+((lo^hh[k])&1);j+1<lo+w;j+=2) swap(t[j],t[j+1]);
                }
                for(int k=0;k<c.n;++k) s[c.p[k]]=c.p[t[k]];
                auto a=checkmatch(s,t,false);
                cout<<argv[i]<<","<<depth<<","<<a.bad<<","<<a.odd<<","<<a.even<<","
                    <<a.hamming<<","<<a.r2<<","<<a.rOdd<<'\n';
            }
            if(depth!=7) q=refine(e);
        }
    }
}
