#include "together.hpp"
#include <random>
using namespace residence;
// Independently charge every subsequence. For the relaxed optimum,
// at a kept demand either hold from the previous kept demand or
// take a miss. Recover at either private level, never for free on skip.
// For feasible schedules independently use both offline optima.
void check(const Chain&c,u a,u b,u penalty,std::mt19937&g){
    Priced<1> t(a,b);Intervals h;h.build(c);
    V<decltype(t)::Price> at(c.n);
    for(auto&v:at){
        v.x=g()%(9*t.unit);v.y=g()%(10*t.unit);
    }
    penalty*=t.unit;
    i64 free=std::numeric_limits<i64>::max(),feasible=free;
    for(u mask=0;mask<(1u<<c.n);mask++){
        Chain k;k.lines=c.lines;
        V<u>last(c.lines);i64 z=0;
        for(u j=1;j<=c.n;j++){
            if(!(mask&(1u<<(j-1)))){z+=penalty;continue;}
            auto x=c.line(j);k.see(x,true);
            u p=0,q=0;
            for(u r=last[x];r<j;r++){p+=at[r].x;q+=at[r].y;}
            z+=std::min(t.hit3,std::min(t.hit1+p,t.hit2)+q);
            last[x]=j;
        }
        free=std::min(free,z);
        Intervals q;q.build(k);
        V<u>p;
        auto w=i64(t.hit1)*k.n+i64(c.n-k.n)*penalty;
        q.best(k,a,p);w+=i64(t.hit2-t.hit1)*p.back();
        q.best(k,b,p);w+=i64(t.hit3-t.hit2)*p.back();
        feasible=std::min(feasible,w);
    }
    for(auto v:at)free-=i64(v.x)*a+i64(v.y)*b;
    for(u j=0;j<2;j++){
        auto v=t.price(c,h,at,penalty,j);
        assert(v==free&&v<=feasible);
        t.witness(c,h,penalty,v);
    }
    auto best=t.search(c,h,penalty,12);
    auto p=t.actual(c,best);
    i64 actual=i64(t.hit1)*p.kept+i64(t.hit2-t.hit1)*p.miss1+i64(t.hit3-t.hit2)*p.miss2+i64(best.erase)*penalty;
    assert(best.certificate<=feasible&&actual>=feasible);
}
int main(){
    std::mt19937 g(409674);
    for(u i=0;i<2500;i++){
        Chain c;c.lines=1+g()%6;u n=g()%10;
        for(u j=0;j<n;j++)c.see(g()%c.lines,true);
        u a=g()%(c.lines+1);u b=a+g()%(c.lines-a+1);
        check(c,a,b,12+g()%28,g);
    }
    std::cout<<"2500 unrestricted-price dual and feasible-work checks\n";
}
