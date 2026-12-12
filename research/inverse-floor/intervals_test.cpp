#include "intervals.hpp"
#include <random>
using namespace residence;
constexpr u many=1u<<28;
// Enumerate every resident subset, every choice whether to keep a
// just-seen line, with free starting placement and bypass. Supersets
// dominate, but explicitly include every eviction.
V<u> brute(const Chain&c,u cap,u start=1){
    u choices=1u<<c.lines;
    V<u> dp(choices,many),ans{0};
    for(u s=0;s<choices;s++)if(u(std::popcount(s))<=cap)dp[s]=0;
    for(u i=start;i<=c.count();i++){
        V<u> nx(choices,many);
        for(u s=0;s<choices;s++)if(dp[s]!=many){
            u bit=1u<<c.line(i);
            u v=dp[s]+(c.cost(i)&&!(s&bit));
            u x=s|bit;
            for(u a=x;;a=(a-1)&x){
                if(u(std::popcount(a))<=cap)nx[a]=std::min(nx[a],v);
                if(!a)break;
            }
        }
        ans.push_back(*std::min_element(nx.begin(),nx.end()));dp.swap(nx);
    }
    return ans;
}
wide checks=0,bounds=0;
void test(const Chain&c){
    Intervals h;h.build(c);V<u> p;
    for(u k=0;k<=c.lines;k++){
        h.best(c,k,p);
        assert(p==brute(c,k));checks++;
        for(u i=1;i<=c.count();i++)if(c.cost(i)){
            auto j=h.previous[i];u count=0,first=0,seen=0;
            for(u t=j+1;t<i;t++){
                u b=1u<<c.line(t);
                if(c.cost(t)){count++;first+=!(b&seen);}
                seen|=b;
            }
            assert(count==h.steps(i)&&first==h.first[i]);
            auto a=brute(c,k,j+1)[i-j-1];
            assert(h.span(i,k,p)<=a);bounds++;
        }
    }
}
int main(){
    for(u n=0,lim=1;n<=7;n++,lim*=4){
        for(u x=0;x<lim;x++){
            Chain c;c.alloc(128);
            for(u j=0;j<n;j++)c.see((x>>(j*2))&1,(x>>(j*2+1))&1);
            test(c);
        }
    }
    std::mt19937 g(32243);
    for(u j=0;j<1500;j++){
        Chain c;c.lines=1+g()%6;u len=2+g()%18;
        for(u i=0;i<len;i++)c.see(g()%c.lines,g()%4!=0);
        test(c);
    }
    Deadlines d(700000);
    for(u i=1;i<=700000;i++)d.add(i);
    for(u i=700000;i;i--){assert(d.last()==i);d.erase(i);}
    std::cout<<checks<<" exhaustive cache optima, "<<bounds<<" internal window bounds checked\n";
}
