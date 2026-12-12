#include "authority.hpp"
using namespace policy;
void row(const Delivery &d,const Demand &a,const Layout &l,u block,int method,int window,
         const A&h,const B&s,const A *lower=nullptr){
    Time t(d,a,s,lower);
    Record c(d,l,t,s);
    if(method<=1){
        Clock old(d,a,method+1);Cover b(d,old,method+1);
        assert(old.issue==t.issue&&old.free==t.free&&old.finish==t.finish);
        assert(b.eager.lead==c.prepared.lead&&b.early==c.e512&&b.lazy.lead==c.sparse.lead);
    }
    if(!h.empty()){
        assert(rotor::fits(l.q,h,s));
        u w=0;
        for(u x=1;x<=l.f;x++)w=std::max(w,h[x]-x);
        assert(c.unseen<=w);
    }
    std::cout<<block<<','<<d.m<<','<<l.f<<','<<method<<','<<window<<','<<c.flips<<','<<c.dmax
        <<','<<t.finish<<','<<t.pending<<','<<c.delivered.lead<<','<<c.sparse.lead<<','<<c.prepared.lead
        <<','<<c.prepared.at<<','<<c.e512<<','<<c.p512<<','<<c.after<<','<<c.unseen<<'\n';
}
int main(int argc,char **argv){
    if(argc!=2)return 2;
    std::ifstream input(argv[1],std::ios::binary);
    Delivery d;Demand a;
    std::cout<<"block,visits,lines,method,window,switches,gap,finish,pending,hot,lazy,eager,at,e512,p512,ahead,unseen\n";
    for(u b0=0;b0<431;b0++){
        d.load(input,b0);d.charge(512,8);d.charge(4096,24);
        a.derive(d,d.ticks);Layout l(d);
        row(d,a,l,b0,0,0,{},B(d.m,0));
        row(d,a,l,b0,1,0,{},B(d.m,1));
        for(u w:{1,32,512,4096}){
            auto h=rotor::range(l.f,w);
            row(d,a,l,b0,2,w,h,rotor::greatest(l.q,h));
            row(d,a,l,b0,3,w,h,rotor::recent(l.q,h));
        }
        Clock sq(d,a,2);Cover cov(d,sq,2);
        u lead=cov.lazy.lead;
        for(u k=1;k<l.f;k++)if(4*k+2>lead+sq.free[d.first[k-1]])lead=4*k+2-sq.free[d.first[k-1]];
        assert(lead<=cov.lazy.lead+2);
        auto h=l.limits(d,sq.free,lead);
        for(bool full:{false,true}){
            auto choose=full?rotor::greatest(l.q,h):rotor::recent(l.q,h);
            row(d,a,l,b0,4+full,0,h,choose,&sq.issue);
            row(d,a,l,b0,6+full,0,h,choose);
        }
        for(u k:{1,2,4}){
            B choose(d.m),count(l.f+1,0);
            for(u i=0;i<d.m;i++)choose[i]=count[l.q[i]]++<k;
            row(d,a,l,b0,8,k,{},choose);
        }
        B parity(d.m);
        for(u i=0;i<d.m;i++)parity[i]=!(d.cursor[i]&16);
        row(d,a,l,b0,9,0,{},parity);
        if(b0%25==0)std::cerr<<b0<<'\n';
    }
}
