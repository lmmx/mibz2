#pragma once
#include "phase.hpp"
namespace shelves{
using namespace residence;
struct Spell{
    u rank=0,d=0,word=0;
    u high(u length)const{return word>>(8*(3-length));}
    bool fit(Spell y)const{auto l=std::min(d,y.d);return high(l)==y.high(l);}
    bool equal(Spell y)const{return d==y.d&&word==y.word;}
};
struct Layout{
    V<Spell> words,ordered;
    V<u> position,prefix,site;
    u n=0,k=0;
    Paths pr;
    void select(const Phase&p,const Bytes&mask,u rule){
        n=p.raw.size();u back=n;position.assign(n,~0u);
        words.clear();
        for(u j=n;j--;){
            auto x=p.rank[j];
            bool yes=rule==0?(mask[x/8]>>(x%8))&1:(!j||back-j==3||(rule==1&&40*x<n));
            if(!yes)continue;
            assert(1<=back-j&&back-j<=3);
            u z=0;
            for(u t=j;t<back;t++)z|=u(p.raw[t])<<(8*(j+2-t));
            position[x]=words.size();
            words.push_back({x,back-j,z});back=j;
        }
        assert(!back);
        k=words.size();site.resize(k);prefix.clear();
        for(u j=0;j<n;j++)if(position[j]!=~0u)prefix.push_back(position[j]);
        assert(prefix.size()==k);
    }
    struct Price{
        u slots=0,active=0,headers=0,classes=0,stores=0,changes=0,one=0,m1=0,m2=0,work=0;
    };
    void order(bool flexible){
        ordered.clear();
        for(auto i:prefix){
            auto w=words[i];assert(w.d>=1&&w.d<=3);
            if(flexible)ordered.push_back(w);
        }
        if(!flexible){
            for(u d=1;d<=3;d++)for(auto i:prefix)if(words[i].d==d){
                auto w=words[i];assert(ordered.empty()||ordered.back().d<d||ordered.back().word<=w.word);
                ordered.push_back(w);
            }
        }
        assert(ordered.size()==k);
    }
    Price play(u form,u width){
        // Form 0 is the old physical line. Form 1 is dense with
        // one or two 32-bit words per selected occurrence.
        // Forms 2 and 3 share a descriptor between a fixed
        // number of neighbours, including deliberately unused words.
        Price q;
        if(form<2){
            for(u j=0;j<k;j++)site[prefix[j]]=form?j*width:words[prefix[j]].rank;
            q.slots=form?k*width:n;
            q.stores=k*(form?width:1);
        }else{
            bool flexible=form==3;
            Spell head,last;u fill=width;
            for(auto w:ordered){
                u j=position[w.rank];
                if(!last.d||!(flexible?last.fit(w):last.equal(w))){last=w;q.classes++;}
                else if(last.d<w.d)last=w;
                if(fill==width||!(flexible?head.fit(w):head.equal(w))){
                    head=w;q.headers++;fill=1;
                }else if(head.d<w.d)head=w;
                assert(fill<width);site[j]=(q.headers-1)*width+fill++;
                assert(head.fit(w));
            }
            q.slots=q.headers*width;q.stores=k+q.headers;
        }
        auto&c=pr.kept;c.lines=(q.slots+15)/16;
        c.rows.clear();c.n=c.offers=0;
        Bytes count(c.lines,0);
        u prev=~0u;
        for(u j=k;j--;){
            u h=site[j]/16;assert(site[j]<q.slots);
            c.see(h,true);q.active+=!count[h]++;q.changes+=h!=prev;prev=h;
        }
        for(auto v:count)q.one+=v==1;
        if(form)assert(q.active==c.lines);
        q.m1=pr.optimal(c,512);q.m2=pr.optimal(c,4096);
        q.work=4*k+8*q.m1+24*q.m2;
        return q;
    }
};
}
