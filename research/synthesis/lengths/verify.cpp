#include "erase.hpp"
#include <random>
using namespace codeword;
long cases,words,masks;
void test(const vector<vector<int>>& a,int sigma) {
    int n=a[0].size();
    ++cases;words+=a.size();
    Erasure g(sigma,n);
    vector<vector<int>> p;
    for(auto& r:a)p.push_back(direct(r,sigma));
    for(int i=0;i<n;i++) {
        int x=sigma,y=-1;
        for(auto& r:a)x=std::min(x,r[i]),y=std::max(y,r[i]);
        g.put(i,{x,x==y});
    }
    g.close();
    int good=(1<<n)-1;
    for(int i:g.kept)good^=1<<i;
    for(int j=0;j<int(a.size());++j)assert(g.complete(a[j],sigma)==p[j]);
    // Independent enumerator. Require invariant claims on the deleted
    // lines and unchanged old-end ranks on the others, for each word.
    int all=0;
    for(int m=0;m<(1<<n);++m) {
        ++masks;
        bool ok=true;
        for(int j=0;ok&&j<int(a.size());++j){
            for(int i=0;ok&&i<n;++i) {
                if(m>>i&1)ok=p[j][i]==p[0][i];
                else{
                    int count=0;
                    for(int k=i+1;k<sigma+n;++k)if((k>=n||!(m>>k&1))&&p[j][k]<p[j][i])++count;
                    ok=count==sigma-1-a[j][i];
                }
            }
        }
        if(ok)all|=m;
        if(m==good)assert(ok);
    }
    assert(all==good);
}
void sets(int sigma,int n){
    int count=1;
    for(int i=0;i<n;i++)count*=sigma;
    assert(count<=16);
    for(int subset=1;subset<1<<count;++subset) {
        vector<vector<int>> a;
        for(int p=0;p<count;++p)if(subset>>p&1) {
            int x=p;vector<int> b;
            for(int i=0;i<n;i++){b.push_back(x%sigma);x/=sigma;}
            a.push_back(b);
        }
        test(a,sigma);
    }
}
void product(int sigma,int n,vector<vector<int>> a) {
    if(!n){test(a,sigma);return;}
    for(int subset=1;subset<1<<sigma;++subset) {
        vector<vector<int>> b;
        for(int r=0;r<sigma;++r)if(subset>>r&1)for(auto u:a) {
            u.push_back(r);b.push_back(u);
        }
        product(sigma,n-1,std::move(b));
    }
}
int main(){
    sets(2,4);sets(3,2);sets(4,2);
    product(3,5,{{}});product(4,4,{{}});
    std::mt19937 rng(325769);
    for(int k=0;k<30000;k++) {
        int s=1+rng()%9,n=1+rng()%11,m=1+rng()%12;
        vector<vector<int>> a(m,vector<int>(n));
        for(int i=0;i<n;i++) {
            int x=rng()%s,width=1+rng()%s;
            for(int j=0;j<m;j++)a[j][i]=(x+(rng()%width))%s;
        }
        test(a,s);
    }
    std::cout<<"families "<<cases<<" completions "<<words<<" deletion sets "<<masks<<"\n";
}
