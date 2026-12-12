#include "forecast.hpp"
#include "../chords/choose.hpp"
namespace grouped {
using namespace groups;
struct Offer {int i,k,first,len;};
struct Price {
    int chosen=0,arcs=0,mass=0,bid=0,plain=0,skip=0,skipped=0,debt=0,steps=0,width=0;
    int intervals=0,holey=0,part=0,allow=0,limits=0,groups=0,maxhole=0;
    long long pack=0,total=0,packed=0;
};
Price forest(const Contacts& c,int type,int fee){
    vector<Offer> a;
    auto& p=c.p;
    Price b;
    for(int i=0;i<int(c.e.size());i++){
        auto v=c.e[i];int j=v.first;
        if(type==0){
            for(int k=v.first+1;k<v.last;k++)if(c.z[k].k>c.z[j].k)j=k;
            a.push_back({i,c.z[j].k,j,1});
        }else if(type==1)a.push_back({i,v.k,j,v.last-v.first});
        else{
            int prior=v.first,best=0,from=-1,to=-1,r=0;
            for(int k=v.first;k<v.last;k++){
                int x=c.z[k].x+c.z[k].k;
                r+=c.z[k].k;
                while(prior<k&&c.z[prior].x+type<x)r-=c.z[prior++].k;
                if(r>best){best=r;from=prior;to=k+1;}
            }
            a.push_back({i,best,from,to-from});
        }
    }
    auto reward=[&](Offer x){return x.k-fee*(x.len-1);};
    std::stable_sort(a.begin(),a.end(),[&](auto x,auto y){return reward(x)>reward(y);});
    chords::DSU d(p.g.size());vector<int> deg(p.g.size()),out(p.g.size()),in(p.g.size());
    for(auto x:a){
        auto v=c.e[x.i];
        if(reward(x)<=0||d.insert(v.u,v.v,false)==chords::EXTERIOR)continue;
        b.mass+=x.k;++b.chosen;b.intervals+=x.len;
        ++deg[v.u];++deg[v.v];++out[v.u];++in[v.v];
        int end=x.first+x.len;
        auto y=c.z[end-1];int span=y.x+y.k-c.z[x.first].x;
        assert(span>=x.k);
        b.holey+=span>x.k;
        if(span>x.k){
            b.maxhole=std::max(b.maxhole,span);b.packed+=x.k;
            b.pack+=(span+63)/64;b.skipped+=span-x.k;
        }
        b.total+=(span+63)/64;
    }
    for(int i=0;i<int(p.g.size());i++){
        b.groups+=deg[i]>0;b.bid+=out[i]>1&&in[i]>1;
        b.part+=out[i]>1;b.debt+=in[i]>1;
        b.width=std::max(b.width,deg[i]);
    }
    return b;
}
}
int main(int argc,char**argv){
    using namespace diag;
    if(argc<2)return 2;
    std::cout<<"block,n,cost,type,fee,v,e,ports,hits,breaks,residual,actions,pieces,holes,selected,skip,pack,total,degree,out,in,both,largest\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
        auto c=read(stem(argv[1],i));
        for(int cost:{-4,-16,2,4,8,12,16,24,32,64}){
            groups::Plan p;p.load(c,cost);
            groups::Contacts t(p);t.form();
            for(auto [mode,fee]:vector<std::pair<int,int>>{{0,0},{1,0},{64,0},{1,4},{1,16}}){
                if(cost<0&&mode!=0)continue;
                auto v=grouped::forest(t,mode,fee);
                std::cout<<i<<','<<c.n<<','<<cost<<','<<mode<<','<<fee<<','<<p.g.size()<<','<<t.e.size()<<','<<t.s.enter<<','<<t.s.hits<<','<<t.s.hits-v.mass<<','<<c.n-p.mass+t.s.hits-v.mass<<','<<v.chosen<<','<<v.intervals<<','<<v.holey<<','<<v.packed<<','<<v.skipped<<','<<v.pack<<','<<v.total<<','<<v.width<<','<<v.part<<','<<v.debt<<','<<v.bid<<','<<v.maxhole<<'\n';
            }
        }
    }
}
