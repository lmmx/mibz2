// Trusted single-cycle exports, little endian. GF(2)[z], bit i = coefficient i.
#include <algorithm>
#include <cassert>
#include <cstdint>
#include <fstream>
#include <iostream>
#include <numeric>
#include <string>
#include <vector>
using namespace std;
using U=uint32_t;
using W=uint64_t;
using Poly=vector<W>;
void trim(Poly& p) {while(!p.empty() && !p.back())p.pop_back();}
int deg(const Poly& p){return p.empty()?-1:64*int(p.size())-1-__builtin_clzll(p.back());}
Poly gcd2(Poly a,Poly b) {
    trim(a);trim(b);
    while(!b.empty()) {
        if(deg(a)<deg(b)){swap(a,b);continue;}
        int k=deg(a)-deg(b),q=k>>6,s=k&63;
        if(!s)for(size_t i=0;i<b.size();++i)a[i+q]^=b[i];
        else {
            a[q]^=b[0]<<s;
            for(size_t i=1;i<b.size();++i)a[i+q]^=(b[i]<<s)|(b[i-1]>>(64-s));
            if(q+b.size()<a.size())a[q+b.size()]^=b.back()>>(64-s);
        }
        trim(a);
    }
    return a;
}
template<class T> int order(const vector<T>& v) {
    int n=int(v.size());assert(n);
    Poly h(1+n/64);h[0]=1;h[n/64]|=W(1)<<(n%64);
    U mask=0;
    for(U x:v) mask|=x;
    while(mask && deg(h)>0) {
        U bit=mask&-mask;mask-=bit;
        Poly p(1+n/64);
        for(int i=0;i<n;++i)if(v[i]&bit)p[i/64]|=W(1)<<(i%64);
        h=gcd2(move(h),move(p));
    }
    return n-deg(h);
}
// Exhaustive independent check via row reduction on binary rotations up to 12.
void check() {
    for(int n=1;n<=12;++n) for(int s=0;s<(1<<n);++s) {
        vector<int> v(n),basis(n);
        int rank=0,t=s;
        for(int j=0;j<n;++j) {
            v[j]=(s>>j)&1;
            int x=t;
            while(x) {
                int h=__builtin_ctz(x);
                if(basis[h])x^=basis[h];else {basis[h]=x;++rank;break;}
            }
            t=(t>>1)|((t&1)<<(n-1));
        }
        assert(rank==order(v));
    }
}
int main(int argc,char** argv) {
    assert(argc==2);check();
    cout<<"block,visits,rank_order,code_order,length_order,bytes,byte_order\n";
    for(int id:{0,2,85,143,207,210}) {
        ifstream src(string(argv[1])+"/"+to_string(id)+".bin",ios::binary);
        auto get=[&](){U u;src.read((char*)&u,4);assert(src);return u;};
        U m=get(),x=get(),k=get(),primary=x;
        vector<U> f(m),h(m),ranks,codes,lens;
        for(U i=0;i<m;++i){f[i]=get();h[i]=get();}
        vector<vector<unsigned char>> words(k);
        for(auto& w:words){w.resize(get());src.read((char*)w.data(),w.size());assert(src);}
        vector<unsigned char> text;
        for(U i=0;i<m;++i) {
            assert(!i || x!=primary);
            auto& w=words.at(h.at(x));
            ranks.push_back(x);codes.push_back(h[x]);lens.push_back(w.size());
            text.insert(text.end(),w.begin(),w.end());x=f.at(x);
        }
        assert(x==primary);
        cout<<id<<','<<m<<','<<order(ranks)<<','<<order(codes)<<','<<order(lens)
            <<','<<text.size()<<','<<order(text)<<endl;
    }
}
