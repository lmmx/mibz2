#include "inherit.hpp"
using namespace inherit;
struct TrialOrder:FromRanks{
    Recover a;
    Paths pr;
    Phase p;
    V<u> address,inv;
    void test(const V<u>&rank,const Bytes&raw,u limit,u rule,bool write=false,u i=0){
        make(rank,raw,limit,rule);
        a.run(s,forward);assert(a.perm==src);
        assert(a.collect(s)==raw);
        if(!write)return;
        u depth=1,col=1,hit=1,bydepth=1,bycol=1,bymask=1,rr=1;
        for(u y=1;y<n;y++){
            bool cut=labels[y]!=labels[y-1];
            rr+=cut;
            depth+=dist[y]!=dist[y-1];col+=colour[y]!=colour[y-1];hit+=(!colour[y])!=(!colour[y-1]);
            u x=forward?lf[y]:y,z=forward?lf[y-1]:y-1;
            bydepth+=cut||dist[x]!=dist[z];bycol+=cut||colour[x]!=colour[z];
            bymask+=cut||(!colour[x])!=(!colour[z]);
        }
        u in=1,out=1,move=1,mixed=1,d=!s.low.empty(),dr=0;
        for(u j=1;j<s.low.size();j++)d+=s.low[j-1]!=s.low[j];
        Rack names(4);
        address.resize(k);inv.resize(k);
        for(u j=0;j<k;j++){
            u x=rows[j];address[j]=names.add(token[x]).code;inv[src[j]]=j;
            if(j){
                in+=s.w[j]!=s.w[j-1];
                out+=token[x]!=token[rows[j-1]];
                move+=token[x]!=token[rows[j-1]]||src[j]!=src[j-1]+1;
                mixed+=token[x]!=token[rows[j-1]]||x!=rows[j-1]+1||rows[src[j]]!=rows[src[j-1]]+1;
            }
        }
        for(u j=1;j<k;j++)dr+=s.w[j]==s.w[j-1]&&inv[j]!=inv[j-1]+1;
        assert(in+dr==move);
        auto&z=pr.kept;z.rows.clear();z.n=z.offers=0;z.lines=names.f+1;
        u x=s.entry;
        for(u j=0;j<k;j++){
            x=inv[x];z.see(Rack::link(address[x])/16,true);
        }
        assert(x==s.entry);
        u f=pr.optimal(z,512),g=pr.optimal(z,4096);
        std::cout<<i;
        for(u v:{rule,n,k,rr,depth,col,hit,bydepth,bycol,bymask,low,d,in,out,move,mixed,dr,
                 s.skip,names.total,z.lines,f,g,4*k+8*f+24*g})std::cout<<'\t'<<v;
        std::cout<<'\n';
    }
};
int main(int argc,char**argv){
    assert(argc==2);
    TrialOrder h;
    u checked=0;
    for(u k:{2u,3u})for(u n=1,max=k;n<=(k==2?12u:8u);n++,max*=k){
        Bytes raw(n);
        V<u> sorted(n),rank(n);
        for(u x=0;x<max;x++){
            for(u j=0,w=x;j<n;j++,w/=k)raw[j]=b(w%k?256-w%k:0);
            bool primitive=true;
            auto cmp=[&](u i,u j){
                for(u a=0;a<n;a++){
                    auto p=raw[(i+a)%n],q=raw[(j+a)%n];if(p!=q)return p<q;
                }
                if(i!=j)primitive=false;
                return false;
            };
            std::iota(sorted.begin(),sorted.end(),0u);std::sort(sorted.begin(),sorted.end(),cmp);
            for(u t=0;t<n;t++)rank[sorted[t]]=t;
            if(!primitive)continue;
            for(u q=1;q<=n;q++)for(u r=0;r<=2;r++){h.test(rank,raw,q,r);checked++;}
        }
    }
    std::cerr<<checked<<" primitive orientation and start checks\n";
    std::cout<<"i\trule\tn\tk\tL\tdepth\tcolour\tmask\tbydepth\tbycolour\tbymask\tlow\td\tin\tout\tmove\tmixed\tholes\tskip\theads\tlines\tm1\tm2\twork\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){
        h.p.read(z,l);
        for(u r=0;r<=2;r++)h.test(h.p.rank,l.raw,(z.n+39)/40,r,true,i);
    });
}
