#include <random>
#include "bounds.hpp"
using namespace gauge;
long long all=0,valid=0,mixed=0,agreed=0;
int graphs=0;
void exhaustive(const Bounds& b){
    const auto& g=b.g;
    vector<int> a(g.order());
    long long count=0;
    auto search=[&](auto& self,int i)->void{
        if(i==g.order()){
            bool yes=b.valid(a);++all;
            assert(yes==b.positive(a,yes));
            if(yes){++count;++valid;}
            return;
        }
        for(int k=-b.h[OUT].dist[i];k<=b.h[IN].dist[i];k++){
            a[i]=k;self(self,i+1);
        }
    };
    long long size=1;
    for(int i=0;i<g.order()&&size<=20000;i++)size*=1+b.h[IN].dist[i]+b.h[OUT].dist[i];
    if(size>20000)return;
    ++graphs;search(search,0);
    for(int s:{0,1})for(int k:{1,2,6}){
        auto t=b.capped(s,k);assert(b.valid(t));
        for(auto x:g.e)assert(1+t[x.at[OUT]]-t[x.at[IN]]<=k);
        if(k==1)for(int d:t)assert(!d);
    }
    if(g.order()>3)return;
    // Brute force even mixed-sign potentials over two letters
    // on tiny graphs. Include every reduced word up to 3 letters.
    vector<vector<int>> words(1);
    for(size_t i=0;i<words.size();i++){
        vector<int> p=words[i];
        if(p.size()==3)continue;
        for(int k:{-2,-1,1,2})if(p.empty()||p.back()!=-k){
            p.push_back(k);words.push_back(p);p.pop_back();
        }
    }
    vector<int> ids(g.order());
    auto test=[&](auto& self,int i)->void{
        if(i==g.order()){
            ++mixed;
            for(auto x:g.e){
                auto z=words[ids[x.at[OUT]]];auto& y=words[ids[x.at[IN]]];
                Bounds::reduce(z,x.label);
                for(int j=int(y.size())-1;j>=0;j--)Bounds::reduce(z,-y[j]);
                for(int k:z)if(k<0)return;
            }
            ++agreed;
            for(int j=0;j<g.order();j++){
                auto y=words[ids[j]];int d=y.size();
                if(d&&y[0]<0)d=-d;
                assert(b.lo[j]<=d&&d<=b.hi[j]);
                vector<int> z;b.letters(j,d,z);assert(z==y);
                a[j]=d;
            }
            assert(b.valid(a));return;
        }
        int n=i==b.root?1:int(words.size());
        for(int j=0;j<n;j++){ids[i]=j;self(self,i+1);}
    };
    for(auto e:g.e)if(e.label>2)return;
    auto old=agreed;test(test,0);assert(agreed-old==count);
}
int main(){
    synthetic([](const Column& c){
        if(c.n>10)return;
        Net g;g.load(c);
        for(auto& x:g.e)x.label=1+(x.label>1);
        Bounds b(g);
        if(b.run())exhaustive(b);
    });
    // Arbitrary unit labels, including mixed outgoing labels.
    std::mt19937 gen(71221);
    for(int i=0;i<1500;i++){
        int n=1+gen()%6;
        Net g;g.v.resize(n);
        for(int k=0;k<n;k++){
            g.add(k,(k+1)%n,1,1+gen()%2);
            if(gen()%2)g.add(k,(k+n-1)%n,1,1+gen()%2);
        }
        g.mark=0;
        for(int k=0;k<g.size();k++)for(int s:{0,1})g.join(k,s);
        Bounds b(g);assert(b.run());exhaustive(b);
    }
    std::cout<<graphs<<" reachable "<<all<<" length assignments "<<valid<<" valid "<<mixed<<" free group assignments "<<agreed<<" positive\n";
}
