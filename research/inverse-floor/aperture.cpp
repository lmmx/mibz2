#include "aperture.hpp"
using namespace aperture;
struct Thin {
    Index idx;Limit g;Tags tag;Residual s;
    void test(u i,const Block&z,const Lap&l){
        auto r=from(z);idx.set(r);
        u a=(idx.n+39)/40;
        for(u h:{1u,2u,4u,8u,16u}){
            g.split(idx,a,h,tag);s.fill(tag,r);
            auto hit=s.audit(l,z.l);u n=s.bwt.size();
            assert(g.occ+n==z.n);
            u is=0,id=0,ib=0,early=0,rs=0,rd=0,inner=0,singles=0;
            for(u x=0;x<a;x++)if(tag.flags[x]==5&&(!x||tag.flags[x-1]!=5))early++;
            for(u j=0;j<n;j++){
                u y=s.yval[j],x=s.xval[j];
                is+=!j||y!=s.yval[j-1]+1;
                id+=!j||x!=s.xval[j-1]+1;
                ib+=tag.flags[y]==2&&(!j||tag.flags[s.yval[j-1]]!=2);
                bool c=!j||s.bwt[j]!=s.bwt[j-1];
                rs+=c;rd+=c||y!=s.yval[j-1]+1;
                inner+=tag.flags[y]==2&&(!j||y!=s.yval[j-1]+1||tag.flags[y-1]!=2);
                singles+=c&&(j+1==n||s.bwt[j+1]!=s.bwt[j]);
            }
            std::cout<<i;
            for(u v:{h,z.n,u(r.size()),a,g.occ,g.level,g.work,g.edges,g.peak,n,s.heads,hit.longest,is,id,ib,inner,early,rs,rd,singles})std::cout<<'\t'<<v;
            std::cout<<'\t'<<hit.paths_hash<<'\n';
        }
    }
};
int main(int argc,char**argv){
    assert(argc==2);
    Thin s;
    std::cout<<"i\th\tn\truns\ta\tocc\tlevel\twork\tedges\tpeak\ts\tpaths\tlong\tis\tid\tib\tinner\tearly\trs\trd\tsingles\thash\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){s.test(i,z,l);});
}
