#include "order.hpp"
#include "../anonymous/test_tape.hpp"
using namespace directions;
int main(){
    std::cout<<"m,k,n,r,period,components,d,power,active,steps,carry,split,longest,results,charge\n";
    for(int m=4;m<=512;m*=2){
        for(int k=0;k<8;k++){
            Bytes y;
            for(int i=0;i<m;i++){
                if(i)y.push_back(0);
                y.insert(y.end(),m,1);
            }
            y.insert(y.end(),m+k,0);
            auto c=from(y,0);auto t=make_tape(c);Book b;Dense d(c);auto u=ColumnWord::source(t);
            auto g=Order::make(u);
            int cycles=0;vector<bool> vis(g.n);
            for(int i=0;i<g.n;i++)if(!vis[i]){
                ++cycles;for(int j=i;!vis[j];j=d.psi[j])vis[j]=true;
            }
            vector<int> v(g.n,-1);vector<bool> q(g.n);
            for(auto a:g.a)for(int j=1;j<a.w;j++){v[a.x+j]=a.y+j;q[a.y+j]=true;}
            int B=g.r();
            for(int i=1;i<g.n;i++)if(!q[i]){
                int h=0;for(int j=i;j>=0;j=v[j])++h;
                B+=h>1?32-__builtin_clz(unsigned(h-1)):0;
            }
            Profile r;auto exacts=exact(g,b,r);
            if(!exacts.n)continue;
            auto a=power(exacts,b,r);
            Sweep s(b,a);auto out=s.run();
            std::cout<<m<<','<<k<<','<<g.n<<','<<g.r()<<','<<d.period<<','<<cycles<<','<<r.charge<<','<<r.powers<<','<<a.r()<<','<<s.b.step<<','<<s.b.carry<<','<<s.b.split<<','<<s.b.longest<<','<<out.r()<<','<<B<<'\n';
        }
    }
}
