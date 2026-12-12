#include "tolls.hpp"
#include <random>
using namespace residence;
// Enumerate all retained subsequences and ideal resident sets. Independent
// of the interval algorithm when deciding the optimum for k slots.
u enumeration(const Chain&c,u cap){
    u limit=1u<<c.lines;
    V<u> d(limit,inf);
    for(u i=0;i<limit;i++)if(u(std::popcount(i))<=cap)d[i]=0;
    for(u i=1;i<=c.n;i++){
        u bit=1u<<c.line(i);V<u> e(limit,inf);
        for(u s=0;s<limit;s++)if(d[s]!=inf){
            u a=d[s]+!(s&bit),v=s|bit;
            for(u y=v;;y=(y-1)&v){
                if(u(std::popcount(y))<=cap)e[y]=std::min(e[y],a);
                if(!y)break;
            }
        }
        d.swap(e);
    }
    return *std::min_element(d.begin(),d.end());
}
u count=0,prices=0,upper=0,optima=0;
void test(const Chain&c){
    Intervals h;h.build(c);u n=c.n;
    V<V<u>> best(c.lines+1,V<u>(n+1,inf));
    V<V<u>> combo(c.lines*c.lines+2*c.lines+1,V<u>(n+1,inf));
    for(u mask=0;mask<(1u<<n);mask++){
        Chain a;a.lines=c.lines;
        for(u j=0;j<n;j++)if(mask&(1u<<j))a.see(c.line(j+1),true);
        u s=n-a.n;
        V<u> misses(c.lines+1);
        for(u k=0;k<=c.lines;k++){
            auto v=enumeration(a,k);misses[k]=v;
            best[k][s]=std::min(best[k][s],v);count++;
        }
        for(u x=0;x<=c.lines;x++)for(u y=x;y<=c.lines;y++){
            auto&v=combo[x*(c.lines+1)+y][s];
            v=std::min(v,4*a.n+8*misses[x]+24*misses[y]);
        }
    }
    for(u d=1;d<=3;d++){
        V<u> price(n),answer(c.lines+1);
        for(;;){
            auto v=freebest(0,d,c,price),t=std::accumulate(price.begin(),price.end(),0u);
            for(u k=0;k<=c.lines;k++)if(v>=k*t)answer[k]=std::max(answer[k],v-k*t);
            prices++;
            u i=0;while(i<n&&price[i]==d)price[i++]=0;
            if(i==n)break;
            price[i]++;
        }
        for(u k=0;k<=c.lines;k++){
            u v=inf;
            for(u s=0;s<=n;s++)v=std::min(v,s+d*best[k][s]);
            assert(v==answer[k]);optima++;
        }
    }
    for(u x=0;x<=c.lines;x++)for(u y=x;y<=c.lines;y++){
        auto&v=combo[x*(c.lines+1)+y];
        V<u> p,q;h.best(c,x,p);h.best(c,y,q);
        auto cost=v[0];
        assert(cost==4*n+8*p.back()+24*q.back());
        Picks a;a.add(c,p,q,8,24);
        V<Piece> order;
        for(u h=1;h<=n;h++)for(u i=0;i<=h;i++)for(u j=0;j<2;j++)
            for(u t=0;t<a.count[h][i][j];t++)order.push_back({h,i,j});
        std::sort(order.begin(),order.end(),[](auto&a,auto&b){return a.gain(8,24)*b.size>b.gain(8,24)*a.size;});
        // Equal-density increments may need their original stable order.
        // Only test at the end of each price class.
        u cut=0;
        for(u i=0;i<order.size();i++){
            auto&p=order[i];cut+=p.size;cost-=p.gain(8,24);
            if(i+1<order.size()&&p.gain(8,24)*order[i+1].size==order[i+1].gain(8,24)*p.size)continue;
            assert(v[cut]<=cost);upper++;
        }
        assert(!cost&&cut==n);
    }
}
int main(){
    for(u n=0;n<=6;n++)for(u s=0;s<(1u<<n);s++){
        Chain c;c.lines=2;
        for(u j=0;j<n;j++)c.see((s>>j)&1,true);
        test(c);
    }
    std::mt19937 g(893);
    for(u j=0;j<400;j++){
        Chain c;c.lines=3;u n=3+g()%5;
        for(u i=0;i<n;i++)c.see(g()%3,true);
        test(c);
    }
    std::cout<<count<<" subsequence optima, "<<prices<<" price vectors, "<<optima<<" strong dualities, "<<upper<<" feasible work bounds\n";
    for(u i=0;i<1000;i++){
        Chain c;c.lines=1+g()%100;u n=g()%5000,step=1+g()%120,offset=g()%step;
        for(u j=0;j<n;j++)c.see(g()%c.lines,true);
        Intervals h;h.build(c);V<u> price(n);
        for(u j=offset;j<n;j+=step)price[j]=1;
        u paid;auto s=tokens(c,h.previous,step,offset,paid);
        for(u d=1;d<=8;d++)assert(s[d-1]==freebest(0,d,c,price));
        assert(paid==std::accumulate(price.begin(),price.end(),0u));
    }
    std::cout<<"8000 packed and scalar comparisons\n";
}
