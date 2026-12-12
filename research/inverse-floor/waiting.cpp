#include "front.hpp"
#include <omp.h>
#include <sstream>
#include <iomanip>
using namespace front;
struct RoomTrial{
    Bytes ticks;
    V<u> order,arrivals;
    V<Slot> table;
    Bytes output,present;
    u miss(const Delivery&d,u cap,u cost){
        Deadlines held(d.m);
        u losses=0;
        for(u j=0;j<d.m;j++){
            if(held.has(j)){
                assert(!d.fresh[j]);held.erase(j);
            }else if(!d.fresh[j]){
                losses++;
                assert(cost==8||ticks[j]==12);ticks[j]+=cost;
            }
            auto t=d.next[j];
            if(t==d.m||!cap)continue;
            if(held.size<cap)held.add(t);
            else if(held.last()>t){held.erase(held.last());held.add(t);}
        }
        assert(held.size==0);
        return losses;
    }
    u get_order(const Delivery&d,u width,double&bits,double&price){
        order.resize(d.active);
        for(u j=0;j<d.active;j++)order[j]=d.cursor[d.first[j]]>>4;
        auto lf=[](u n){return std::lgamma(n+1.0)/std::log(2.0);};
        price=bits=lf(d.active);
        for(u i=0;i<d.active;i+=width){
            u end=std::min(d.active,i+width);
            std::sort(order.begin()+i,order.begin()+end);
            price-=lf(end-i);
        }
        auto g=std::min(d.active,width);
        bits-=(d.active-g)*std::log2(double(g))+lf(g);
        return g;
    }
    wide play(const Delivery&d,const Demand&a,u i,u width,std::ostream&out){
        double bits=0,price=0;
        u g=get_order(d,width,bits,price),reserve=g+1;
        ticks.assign(d.m,4);
        auto m1=miss(d,512-reserve,8),m2=miss(d,4096-reserve,24);
        u clock=0,sent=0,live=0,high=0,drain=0,pending=0,peak=0,ready=0,bytes=0,delay=0;
        wide lag=0;
        table.resize(d.s.size());present.assign(d.s.size(),0);arrivals.resize(d.s.size());
        output.resize(a.output.size());
        V<b> stores;u cursor=0;
        auto supply=[&](u when){
            u h=order[sent++];
            assert(!present[h]);present[h]=1;arrivals[h]=when+2;live++;
            high=std::max(high,live);
            assert(live<=reserve);
            std::memcpy(table[h].a,d.s[h].a,32);std::memcpy(table[h].a+8,d.s[h].a+8,32);
        };
        auto emit=[&](u room){
            while(room&&cursor<stores.size()){
                u q=stores[cursor++];
                assert(bytes+q<=ready);
                std::memcpy(output.data()+bytes,a.output.data()+bytes,q);bytes+=q;
                room--;pending--;
            }
        };
        for(u n=0;n<g;n++){supply(clock);clock+=2;}
        u x=d.primary,hits=0;
        for(u j=0;j<d.m;j++){
            auto y=x&address,h=y>>4;
            assert(y==d.cursor[j]&&present[h]);
            bool introducing=present[h]==1;
            assert(introducing==bool(d.fresh[j]));
            u free=ticks[j];
            if(introducing){
                assert(clock>=arrivals[h]);hits++;
                auto lifetime=clock-arrivals[h];lag+=lifetime;delay=std::max(delay,lifetime);
                if(sent<d.active){supply(clock);free-=2;}
            }
            emit(free);
            x=table[h].a[y&15];
            assert(x==d.s[h].a[y&15]);
            if(introducing){live--;present[h]=2;}
            u count=a.amount[j];ready+=count;
            while(count){
                auto n=std::min(32u,std::bit_floor(count));
                stores.push_back(b(n));count-=n;pending++;
            }
            peak=std::max(peak,pending);
            clock+=ticks[j];
        }
        assert(!live&&hits==d.active&&sent==hits&&(x&address)==d.primary);
        drain=pending;emit(drain);clock+=drain;
        assert(!pending&&output==a.output&&bytes==ready);
        for(auto h:order)assert(!std::memcmp(&table[h],&d.s[h],64));
        auto service=4*d.m+8*m1+24*m2;
        assert(clock==service+2*g+drain);
        out<<i;
        for(u v:{width,g,d.n,d.m,d.active,m1,m2,service,peak,drain,high,delay,clock,bytes})out<<'\t'<<v;
        out<<'\t'<<lag<<'\t'<<bits<<'\t'<<price<<'\n';
        return room::consume(output);
    }
};
int main(int argc,char**argv){
    assert(argc==2);std::ifstream in(argv[1],std::ios::binary);
    std::cout<<"i\twidth\tg\tn\tk\tactive\tm1\tm2\twork\tpeak\tdrain\tlines\tdelay\tpaid\tdecoded\tlag\tbits\tprice\n";
    V<u> widths{1,2,4,8,16,32,64,128,192,256,320,384,448,480,496,504,510,511};
    V<wide> sums(widths.size(),0);
    for(u base=0;base<431;base+=12){
        auto size=std::min(12u,431-base);
        V<Delivery> d(size);
        V<std::string> out(size);
        V<V<wide>> checks(size,V<wide>(widths.size()));
        for(u j=0;j<size;j++)d[j].load(in,base+j);
        #pragma omp parallel for num_threads(3) schedule(dynamic)
        for(u j=0;j<size;j++){
            std::ostringstream o;o<<std::setprecision(15);
            Demand a;RoomTrial t;a.derive(d[j],d[j].ticks);
            u crc=~0u;for(b c:a.output)crc=feed(crc,c);assert(~crc==d[j].expected);
            for(u w=0;w<widths.size();w++)checks[j][w]=t.play(d[j],a,base+j,widths[w],o);
            out[j]=o.str();
        }
        for(u j=0;j<size;j++){
            std::cout<<out[j];
            for(u w=0;w<widths.size();w++)sums[w]+=checks[j][w];
        }
        std::cerr<<"through "<<base+size-1<<"\n";
    }
    assert(in.peek()==EOF);
    for(auto x:sums)assert(x*4==2207528678264994632ULL);
}
