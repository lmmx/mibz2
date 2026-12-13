#include "unamb.hpp"
using namespace unamb;
struct Audit {
    // New cyclic text in arc order. Each arc takes its first
    // letter, then joins a d-prefix identical to its own tail.
    // Check the complete correspondence and sort independently.
    V<u> pos,old,hist,tmp,group,work,sa,index,psi;
    Bytes word;
    u different_L=0,different_text=0,levels=0;
    void compare(const Scan&s,const Graph&g,const Answer&a,u p,const Bytes&l) {
        auto order=g.alternate(a);u n=g.n;
        pos.assign(n,inf);word.resize(n);
        for(u j=0;j<n;j++){
            u i=order[j];assert(i<n&&pos[i]==inf);pos[i]=j;word[j]=s.text[i];
        }
        auto t=[&](u i){return (n+i-g.cut)%n;};
        for(u j=0;j<n;j++){
            u x=(order[j]+1)%n,y=order[(j+1)%n];
            assert(g.at[t(x)]==g.at[t(y)]);
        }
        group.resize(n);sa.resize(n);old.resize(n);u m=0;
        for(u j=0;j<n;j++){
            if(!j||s.lcp[j]<=g.d)++m;
            u i=s.sa[j];old[i]=m-1;sa[j]=pos[i];group[sa[j]]=m-1;
        }
        // Stable radix doubling from d+1. Sorting is checked below
        // by the defining shift relation at all adjacent rotations.
        u length=g.d+1;
        tmp.resize(n);work.resize(n);levels=0;
        while(m<n){
            levels++;assert(length<n);
            hist.assign(m,0);
            for(u i:group)hist[i]++;
            std::exclusive_scan(hist.begin(),hist.end(),hist.begin(),0u);
            for(u i:sa){
                u j=i<length?i+n-length:i-length;
                tmp[hist[group[j]]++]=j;
            }
            m=0;
            for(u j=0;j<n;j++){
                u y=tmp[j],z=j?tmp[j-1]:y;
                if(!j||group[y]!=group[z]||group[(y+length)%n]!=group[(z+length)%n])m++;
                work[y]=m-1;
            }
            group.swap(work);sa.swap(tmp);length*=2;
        }
        psi.resize(n);different_L=0;different_text=0;
        std::array<u,256> sums{};
        for(u j=0;j<n;j++){
            u y=sa[j];assert(group[y]==j&&old[order[y]]==old[s.sa[j]]);
            if(j){
                u z=sa[j-1];
                assert(word[z]<word[y]||(word[z]==word[y]&&group[(z+1)%n]<group[(y+1)%n]));
            }
            sums[word[y]]++;
        }
        std::exclusive_scan(sums.begin(),sums.end(),sums.begin(),0u);
        Bytes bwt(n);
        for(u j=0;j<n;j++){
            b c=word[(sa[j]+n-1)%n];
            bwt[j]=c;different_L+=c!=l[j];
            psi[sums[c]++]=j;
        }
        u x=p;
        for(u i=0;i<n;i++){
            assert(!i||x!=p);x=psi[x];
            assert(bwt[x]==word[(sa[p]+i)%n]);
            different_text+=bwt[x]!=s.text[i];
        }
        assert(x==p&&different_text&&different_L);
    }
};
int main(int argc,char**argv){
    assert(argc==4);
    u rank=std::stoul(argv[2]),team=std::stoul(argv[3]);
    Graph g;Audit v;
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){
        if(i%team!=rank)return;
        Scan s(l.raw,l.when);assert(s.sa[z.p]==0);
        int no=int(s.edge)-2,yes=std::min(z.n-1,s.maximum+1);u tries=0;
        auto test=[&](u k,bool audit=false){
            assert(k>=s.edge-1);g.prepare(s,k,s.anchor);
            auto w=g.spans();
            if(audit){
                auto q=g.tree();
                assert(w.unique()==q.unique());return q;
            }
            tries++;return w;
        };
        while(yes-no>1){
            int mid=no+(yes-no)/2;
            if(test(mid).unique())yes=mid;
            else no=mid;
        }
        assert(test(yes,true).unique());u nodes=g.m,branches=0;
        for(u y=0;y<g.m;y++)branches+=g.many[y];
        u type=0,x=0,y=0;
        v.different_text=v.different_L=v.levels=0;
        if(no>=int(s.edge)-1){
            auto a=test(no,true);assert(!a.unique());
            type=1+a.last;x=a.a;y=a.b;
            v.compare(s,g,a,z.p,z.l);
        }
        std::cout<<i;
        for(u h:{z.n,s.edge,s.anchor,s.maximum,u(yes+1),nodes,branches,tries,
                type,x,y,v.different_text,v.different_L,v.levels})std::cout<<'\t'<<h;
        std::cout<<std::endl;
    });
}
