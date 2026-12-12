#include "pair.hpp"
using namespace partial;
using std::cout;
int main(){
    Price checks=0,always=0,varies=0,agree=0,nontrivial=0,inst=0,maxnew=0;
    CountBill bill{};
    for(int n=1;n<=8;n++)for(int mask=0;mask<(1<<(n-1));mask++){
        Map q;
        auto gen=[&](auto&& gen,int l,int a)->void{
            if(l==n){
                if(q.empty())return;
                for(int c=0;c<=n-a;c++){
                    auto m=q;
                    for(auto& t:m)t={t.l+c,t.r+c,t.lo-c,t.hi-c};
                    ++inst;
                    int lo[9][9]{},hi[9][9]{};
                    for(int x=0;x<=n;x++)for(int y=x+1;y<=n;y++)lo[x][y]=n+1;
                    int g[10]{};
                    auto rec=[&](auto&& rec,int x,int y)->void{
                        if(x>m.back().r){
                            int t[9];int cur=c;
                            for(int i=0;i<=n;i++){
                                t[i]=cur;cur+=g[i];
                            }
                            int s[9];for(int i=0;i<=n;i++)s[i]=t[t[t[t[i]]]];
                            for(int i=0;i<n;i++)for(int j=i+1;j<=n;j++){
                                lo[i][j]=min(lo[i][j],s[j]-s[i]);
                                hi[i][j]=max(hi[i][j],s[j]-s[i]);
                            }
                            return;
                        }
                        auto w=m[name(m,x)];
                        for(int j=max(y,w.lo);j<=w.hi;j++){
                            assert(!g[x+j]);g[x+j]=1;rec(rec,x+1,j);g[x+j]=0;
                        }
                    };
                    rec(rec,c,-n);
                    Joint u{m,bill,{}};
                    for(int i=0;i<n;i++)for(int j=i+1;j<=n;j++){
                        ++checks;
                        Range l=u.power(i,4),r=u.power(j,4);
                        int result=r.l-l.l;
                        if(r.h-l.h!=result){
                            assert(lo[i][j]!=hi[i][j]);++varies;
                        }else{
                            ++agree;
                            Price before=bill.recursion;
                            int z=u.query(i,j,4,result,65536);
                            maxnew=max(maxnew,bill.recursion-before);
                            assert(z&&((z>0)==(lo[i][j]==hi[i][j])));
                            if(z>0){
                                ++always;
                                nontrivial+=result>0&&l.l!=l.h;
                            }else ++varies;
                        }
                    }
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
    cout<<"instances "<<inst<<" checks "<<checks<<" extrema agree "<<agree<<" constant "<<always<<" variable "<<varies<<" positive sliding "<<nontrivial<<" nodes "<<bill.recursion<<" most "<<maxnew<<"\n";
}
