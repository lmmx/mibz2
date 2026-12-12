#include "phase.hpp"
#include <omp.h>
#include <sstream>
#include <set>
using namespace residence;
std::set<std::string> chosen;
struct Align:Phase{
    std::ostringstream out;
    V<u> psi,id;
    u n=0,i=0;
    bool full=false;
    void record(const std::string&key,bool two){
        mark[0]=1;u anchors=0,last=n;
        starts.clear();
        for(u j=n;j--;){
            anchors+=mark[j];
            if(last-j==3||(mark[j]&&(!two||last-j==2||!j))){
                starts.push_back(j);last=j;
            }
        }
        std::reverse(starts.begin(),starts.end());u k=starts.size();
        assert(!starts[0]&&k>=(n+2)/3);
        auto&c=price.kept;c.n=c.offers=0;c.rows.clear();c.lines=(n+15)/16;
        u jumps[4]{};
        for(u h=0;h<k;h++){
            u j=starts[h],d=(h+1<k?starts[h+1]:n)-j;
            assert(d>=1&&d<=3);jumps[d]++;
            c.see(rank[j]>>4,true);
        }
        u a=price.optimal(c,512),b=price.optimal(c,4096);
        u active=0,runs=0,q=0,w=0;
        if(full){
            id.assign(n,inf);
            for(u j:starts)id[rank[j]]=0;
            u at=0,pr=inf;
            for(u j=0;j<n;j++)if(id[j]!=inf){
                id[j]=at++;
                active+=(pr>>4)!=(j>>4);runs+=pr==inf||j!=pr+1;
                pr=j;
            }
            assert(at==k);
            c.n=0;c.rows.clear();c.lines=(k+15)>>4;
            for(u h:starts)c.see(id[rank[h]]>>4,true);
            q=price.optimal(c,512);w=price.optimal(c,4096);
        }
        out<<i<<'\t'<<key;
        for(auto v:{n,anchors,k,jumps[1],jumps[2],jumps[3],a,b,4*k+8*a+24*b,active,runs,q,w,full?4*k+8*q+24*w:0})out<<'\t'<<v;
        out<<'\n';
    }
    void go(u block,bool all){
        n=rank.size();i=block;full=all;
        psi.resize(n);mark.resize(n);
        for(u j=0;j<n;j++)psi[rank[j]]=rank[j+1==n?0:j+1];
        auto pair=[&](std::string name,auto fill){
            bool a=!full||chosen.count(name+"a"),b=!full||chosen.count(name+"b");
            if(!a&&!b)return;
            fill();
            if(a)record(name+"a",false);
            if(b)record(name+"b",true);
        };
        auto select=[&](std::string name,auto pred){
            pair(name,[&]{for(u j=0;j<n;j++)mark[j]=pred(j);});
        };
        for(u div:{8,12,16,18,20,24,28,32,36,40,44,48,52,56,60,64,72,80,96,112,128,192,256}){
            select("low"+std::to_string(div),[&](u j){return rank[j]*div<n;});
        }
        for(u d:{32,64}){
            for(u a=1;a<d;a++)select("bin"+std::to_string(d)+"_"+std::to_string(a),[&](u j){return rank[j]*d/n==a;});
        }
        for(u width:{4,8,16,32}){
            V<u> gap((n+width-1)/width);
            for(u j=0;j<n;j+=width){
                u m=std::min(j+width,n);
                auto [lo,hi]=std::minmax_element(psi.begin()+j,psi.begin()+m);
                gap[j/width]=*hi-*lo;
            }
            for(u t:{32,128,512,2048,8192,32768,131072,524288}){
                select("fan"+std::to_string(width)+"_"+std::to_string(t),[&](u j){return gap[rank[j]/width]>=t;});
            }
        }
        for(u c:{34,44,47,48,49,50,51,52,53,54,55,56,57,58,80,81,91,92,93,97,101,110,112,123,125}){
            select("F"+std::to_string(c),[&](u j){return raw[j]==c;});
        }
        for(u r:{4,6,8,12,16,20,24,28,32,40,48,64})
            pair("minimum"+std::to_string(r),[&]{minimum(r);});
        for(u t:{4,16,64,256,1024,4096,16384,65536,262144}){
            select("break"+std::to_string(t),[&](u j){
                auto x=rank[j];return x+1==n||psi[x+1]-psi[x]>=t;
            });
        }
    }
};
int main(int argc,char**argv){
    assert(argc==3||argc==4);u workers=std::stoul(argv[2]);assert(workers<=3);
    std::ifstream f(argv[1],std::ios::binary);assert(f);
    bool full=argc==4;
    if(full){
        std::ifstream g(argv[3]);std::string x;while(g>>x)chosen.insert(x);
        assert(!chosen.empty());
    }
    std::cout<<"i\tname\tn\tanchors\tk\tone\ttwo\tthree\ta\tb\twork\tactive\tsegments\ta2\tb2\twork2\n";
    u j=0,jobs=0;
    for(u base=0;base<431;base+=54){
        u m=std::min(54u,431-base);
        V<Align> group;V<u> ids;
        for(u i=0;i<m;i++){
            auto&t=group.emplace_back();t.load(f);
            if(!full&&(t.rank.size()<=450000||j++%10))group.pop_back();
            else ids.push_back(base+i);
        }
        u len=group.size();
        #pragma omp parallel for schedule(dynamic,1) num_threads(workers)
        for(u i=0;i<len;i++)group[i].go(ids[i],full);
        for(auto&t:group)std::cout<<t.out.str();
        jobs+=len;std::cout.flush();std::cerr<<"through "<<base+m-1<<" in "<<jobs<<" jobs\n";
    }
    assert(f.peek()==EOF&&jobs==(full?431:24));
}
