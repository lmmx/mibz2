#include "samegaps.hpp"
#include "separate.hpp"
using namespace samegaps;
int main(int argc,char**argv){
    assert(argc==4);
    auto file=load(argv[2]);
    std::ofstream rec(argv[3]);assert(rec);
    Ledger z;
    std::cout<<"block\tmode\taccepted\tindependent\tseparate\tpartial\tgroups\n";
    rec<<"block\tgroup\thits\tclean\tdistinct\tfree\tphase\tequal\tcommon\tfront\ttail\tnegative\tpositive\tneutral\tdelta\treal\n";
    each(argv[1],[&](u i,const Block&b,const Lap&l,const Bytes&){
        if(file[i].empty())return;
        z.bind(b,l);auto list=separate::prepare(b,l);
        auto after=next_letter(b);V<Twist> chosen;
        for(auto&r:file[i]){
            z.clear();chosen.clear();
            u clean=0,distinct=0,free=0,phase=0,equal=0,common=0,front=0,tail=0,negative=0,positive=0,neutral=0;
            int change=0;
            for(u k:r.indices){
                Twist h;assert(Twist::make(b,l,after,k,h));chosen.push_back(h);
                auto q=z.eval(h);
                clean+=q.clean;distinct+=q.distinct;free+=z.allow(q);phase+=q.phase;equal+=q.equal();
                common+=q.front&&q.tail;front+=q.front;tail+=q.tail;
                change+=q.delta;negative+=q.delta<0;positive+=q.delta>0;neutral+=q.delta==0;
                z.reserve(q);
            }
            int real=int(z.shape.joined(chosen))-int(z.shape.sum.back());
            if(clean==chosen.size()&&distinct==chosen.size()&&free==chosen.size())assert(change==real);
            rec<<i;
            for(u v:{r.group,u(chosen.size()),clean,distinct,free,phase,equal,common,front,tail,negative,positive,neutral})
                rec<<'\t'<<v;
            rec<<'\t'<<change<<'\t'<<real<<'\n';
        }
        V<Price> terms;for(auto&x:list)terms.push_back(z.eval(x.twist));
        for(u mode=0;mode<9;mode++){
            u taken=0,available=0,disjoint=0,cursor=0,groups=0;
            Bytes busy(b.symbol.size()),placed(b.symbol.size());
            separate::Partition group;group.reset();z.clear();
            for(u k=0;k<list.size();k++){
                auto&p=terms[k];auto&c=list[k];auto&t=c.twist;
                if(!p.eligible(mode))continue;
                available++;
                if(t.clear(busy)){t.take(busy);taken++;}
                if(c.lo<cursor||!t.clear(placed)||(mode&&!z.allow(p)))continue;
                disjoint++;t.take(placed);z.reserve(p);group.append(c);
                if(group.group.size()<44)continue;
                group.solve();
                if(group.score>=22){cursor=group.hi+32;groups++;group.reset();z.clear();}
            }
            std::cout<<i;
            for(u v:{mode,available,taken,disjoint,u(group.group.size()),groups})std::cout<<'\t'<<v;
            std::cout<<'\n';
        }
    });
}
