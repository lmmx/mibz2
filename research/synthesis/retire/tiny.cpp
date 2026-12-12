#include "retire.hpp"
#include <random>
using namespace debit;
int main() {
    D tried=0,good=0,z=0;
    auto test=[&](Column c){
        ++tried;
        Dense d(c);
        if(d.period!=c.n)return;
        ++good;
        Source u;
        vector<int> widths;
        for(auto e:c.runs)widths.push_back(e.len);
        u.layout(widths,c.primary);
        int k=0;
        for(auto e:c.runs){
            int r=0;
            while(r<e.len){
                auto& a=u.strips[k];
                a.to=e.dest+r;a.a=e.symbol;
                r+=u.weight(k++);
            }
        }
        Source v=u;
        Pool<3> a(u.n),b(u.n);u.write<true>(a);v.write<false>(b);
        assert(a.output==b.output&&a.c.area==b.c.area&&a.c.calls==b.c.calls);
        assert(a.c.depth==a.c.maxopen&&a.c.opens==a.c.pos);
        assert(a.c.opens<=a.c.first&&a.c.opens<=a.c.calls);
        int p=c.primary;
        for(Byte x:a.output){assert(x==d.f[p]);p=d.psi[p];}
        z+=b.c.opens-a.c.opens;
    };
    for(int k:{2,3})for(int n=1,m=k;n<=(k==2?14:9);n++,m*=k)for(int h=0;h<m;h++){
        Bytes x;int l=h;
        for(int j=0;j<n;j++){x.push_back(l%k);l/=k;}
        test(from(x,h%n));
    }
    std::mt19937 rng(5729);
    for(int i=0;i<10000;i++){
        Bytes raw;
        int n=4+rng()%210,d=2+rng()%8;
        for(int j=0;j<n;j++)raw.push_back(rng()%d);
        test(encode(raw));
    }
    for(int n=1;n<900;n++) {
        Bytes r(n,0);r.back()=1;test(encode(r));
        if(n>64)n+=84;
    }
    std::cout<<"tested "<<tried<<" full "<<good<<" omitted "<<z<<"\n";
}
