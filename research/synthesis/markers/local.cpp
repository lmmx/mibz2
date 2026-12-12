#include "layout.hpp"
using namespace markers;
int main(){
    std::mt19937_64 deck(712);
    long long scanned=0,bin=0,cross=0,top=0;
    int tests=0;
    for(int h=0;h<5000;h++){
        int m=1+deck()%1822,b=1+deck()%32;
        vector<int> d;
        for(int k=m;k;k--){
            int x=deck()%k;
            if(h%4==0)x=0;
            if(h%4==1)x=k-1;
            if(h%8==2)x=std::min(k-1,int(k/2/b*b));
            d.push_back(x);
        }
        Work w;auto a=packets(d,b,w);
        for(int k=int(a.size())-1;k;k--){
            auto& y=a[k];
            vector<int> z(y.n),v(y.lost.size());
            std::iota(z.begin(),z.end(),0);
            for(auto e:y.lost)v[e.time]=e.rank;
            for(int i=0;i<int(v.size());i++){
                int j=d[m-y.n+i];assert(v[i]==z[j]);z.erase(z.begin()+j);
            }
        }
        Physical p(m,b);Route r(p);r.compile(d);
        int i=0;
        for(auto x:p.order)if(!x.side){
            int z=a[x.k].lost.size();
            for(int j=0;j<z;j++)assert(p.clock[i+j]==(p.q-x.k)*b+j);
            vector<int> left(r.first.begin()+i,r.first.begin()+i+z),right(r.second.begin()+i,r.second.begin()+i+z);
            auto e=decode(left),f=decode(right);
            for(int j=0;j<z;j++)assert(e[f[j]]==j&&f[j]==a[x.k].lost[j].time);
            i+=z;
        }
        assert(i==m);scanned+=w.hit;cross+=w.cross;bin+=w.bins;top+=w.heavy;++tests;
    }
    std::cout<<tests<<" inputs with "<<scanned<<" local ranks, "<<bin<<" touched bins, "<<cross<<" cross bin, "<<top<<" beyond first packed word\n";
}
