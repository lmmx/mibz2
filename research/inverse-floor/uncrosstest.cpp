#include "lchange.hpp"
#include "uncross.hpp"
#include <unordered_map>
using namespace uncross;
struct Case{
    Bytes l;
    V<u> when;
    Chains c;
    u best=0,unit=0;
    V<u> conflicts;
    void build(const Necklace&p){
        u n=p.word.size();when=p.sa;l.resize(n);
        for(u j=0;j<n;j++)l[j]=p.word[(when[j]+n-1)%n];
        c.build(l,when);c.labels(l);
        Bound q;best=unit=n;
        for(u j=0;j<4;j++){
            best=std::min(best,q.price(n,c.ends,n*j/4));
            unit=std::min(unit,q.price(n,c.ends,n*j/4,true));
        }
        u mass=0,amount=0;
        for(u mask=0;mask<(1u<<c.ends.size());mask++){
            u w=0;bool ok=true;
            for(u i=0;i<c.ends.size();i++)if(mask>>i&1){
                auto&e=c.ends[i];w+=e.weight;
                for(u j=0;j<i;j++)if(e.crosses(c.ends[j])){
                    conflicts.push_back((1u<<e.gap)|(1u<<c.ends[j].gap));
                    if(mask>>j&1)ok=false;
                }
            }
            if(ok){mass=std::max(mass,w);amount=std::max(amount,u(std::popcount(mask)));}
        }
        assert(mass<=best&&amount<=unit);
        for(u i=0;i+2<n;i++)if(l[i]!=l[i+2]){
            u a=when[i],b=when[i+1],d=when[i+2],j=i+u((b+n-a)%n<(d+n-a)%n);
            if(l[j]!=l[j+1])conflicts.push_back(3u<<i);
        }
        std::sort(conflicts.begin(),conflicts.end());
        conflicts.erase(std::unique(conflicts.begin(),conflicts.end()),conflicts.end());
    }
    wide describe(u mask,bool&closed)const{
        u n=l.size();std::array<u,16> id{};
        for(u j=1;j<n;j++)id[j]=id[j-1]+((mask>>(j-1))&1);
        closed=true;wide key=0;
        for(u a=0;a<n;){
            u e=a+1;while(e<n&&id[e]==id[a])e++;
            std::array<u,3> last{inf,inf,inf},count{};
            for(u j=a;j<e;j++){
                u x=l[j],y=id[c.lf[j]];count[x]++;
                if(last[x]!=inf&&last[x]!=y)closed=false;
                last[x]=y;
            }
            for(u x=0;x<3;x++)for(u j=0;j<count[x];j++)key=key*4+x;
            a=e;
        }
        return key;
    }
    bool forced(u mask)const{
        for(u z:conflicts)if(!(mask&z))return false;
        return true;
    }
    void check(u mask)const{
        u w=0,amount=0;
        for(auto&e:c.ends)if(!(mask>>e.gap&1)){w+=e.weight;amount++;}
        for(u i=0;i+1<l.size();i++)if(!(mask>>i&1))assert(!(mask>>c.terminal[i]&1));
        u free=l.size()-1-std::popcount(mask);
        assert(free<=w&&w<=best&&amount<=unit);
    }
};
void test(u s,u n,u words){
    V<Case> all;Necklace p;
    for(u i=0;i<words;i++)if(p.build(n,s,i)){all.emplace_back();all.back().build(p);}
    u closed=0,unique=0,total=0;
    V<wide> ids(all.size());
    for(u mask=0;mask<(1u<<(n-1));mask++){
        std::unordered_map<wide,u> count;
        for(u i=0;i<all.size();i++){
            bool ok=false;total++;
            auto z=all[i].describe(mask,ok);
            if(ok){ids[i]=z;count[z]++;closed++;}else ids[i]=~wide(0);
        }
        for(u i=0;i<all.size();i++)if(ids[i]!=~wide(0)){
            bool one=count[ids[i]]==1;
            assert(one==all[i].forced(mask));
            if(one){all[i].check(mask);unique++;}
        }
    }
    std::cout<<s<<'\t'<<n<<'\t'<<all.size()<<'\t'<<total<<'\t'<<closed<<'\t'<<unique<<std::endl;
}
int main(){
    std::cout<<"alphabet\tn\tnecklaces\tpartitions\tclosed\tunique\n";
    for(u s:{2,3}){
        u words=1;
        for(u n=1;n<=(s==2?11:8);n++)test(s,n,words*=s);
    }
}
