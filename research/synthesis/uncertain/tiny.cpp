#include "path.hpp"
#include <random>
using namespace partial;
using std::cout;
Price examples=0,maps=0,checks=0,slopes[12]{};
void test(int n,Map q,int k,Profile& p){
    Possible h(q,n,k,p);++examples;
    vector<int> f(n,-1),lo(n,n+1),hi(n,n+1);
    Bytes stay(n);
    auto rec=[&](auto&& rec,int x,int y)->void{
        if(x>q.back().r){
            ++maps;
            for(int u=0;u<n;u++){
                int v=u;
                for(int j=0;j<k&&v>=0;j++)v=f[v];
                if(v<0)continue;
                if(v==u)stay[u]=1;
                else if(v<u)lo[u]=min(lo[u],u-f[u]);
                else hi[u]=min(hi[u],f[u]-u);
            }
            return;
        }
        auto w=q[name(q,x)];
        for(int j=max(w.lo,y);j<=w.hi;j++){
            assert(x+j>=0&&x+j<n&&f[x+j]==-1);f[x+j]=x;
            rec(rec,x+1,j);f[x+j]=-1;
        }
    };
    rec(rec,q.front().l,-n);
    auto check=[&](Costs& a,bool rev,vector<int> m){
        int r=-1;
        for(auto t:a){
            assert(t.l>r&&t.l<=t.r&&t.r<n);r=t.r;++slopes[t.j];
            for(int x=t.l;x<=t.r;x++){
                int y=rev?n-1-x:x;
                assert(m[y]==t.at(x));m[y]=n+1;
            }
        }
        for(int i:m)assert(i==n+1);
    };
    check(h.right,false,lo);check(h.left,true,hi);
    for(int l=0;l<n;l++){
        bool v=false;
        for(int r=l;r<n;r++){
            v|=stay[r]||lo[r]<=n||hi[r]<=n;
            assert(v==h.any(l,r));++checks;
        }
    }
}
int main(){
    Profile p{};
    for(int n=1;n<=8;n++){
        for(int mask=0;mask<(1<<(n-1));mask++){
            Map q;
            auto gen=[&](auto&& gen,int l,int a)->void{
                if(l==n){
                    if(!q.empty())for(int c=0;c<=n-a;c++){
                        auto m=q;
                        for(auto& t:m)t={t.l+c,t.r+c,t.lo-c,t.hi-c};
                        for(int k:{1,2,3,4,7})test(n,m,k,p);
                    }
                    return;
                }
                int r=l+1;while(r<n&&!(mask&(1<<(r-1))))++r;
                gen(gen,r,a);
                for(int w=1;w<=r-l;w++){
                    q.push_back({a,a+w-1,l-a,r-a-w});gen(gen,r,a+w);q.pop_back();
                }
            };
            gen(gen,0,0);
        }
    }
    std::mt19937 rng(20261212);
    for(int i=0;i<8000;i++){
        int n=8+rng()%90,u=0,g=0;
        Map q;
        while(u<n){
            int w=min(1+int(rng()%8),n-u),v=(int(rng())&1)?w:0;
            if(i%2&&q.size()<2&&w>2)v=w-1;
            if(v){q.push_back({g,g+v-1,u-g,u+w-g-v});g+=v;}u+=w;
        }
        if(!q.empty()){
            int c=rng()%(n-g+1);
            for(auto& t:q)t={t.l+c,t.r+c,t.lo-c,t.hi-c};
            test(n,q,1+rng()%9,p);
        }
    }
    cout<<"instances "<<examples<<" maps "<<maps<<" follower intervals "<<checks<<" slopes";
    for(auto x:slopes)cout<<" "<<x;
    cout<<"\n";
}
