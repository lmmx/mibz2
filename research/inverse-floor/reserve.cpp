#include "early.hpp"
#include <chrono>
using namespace early;
using Clock=std::chrono::steady_clock;
wide ns(Clock::time_point a){return std::chrono::duration_cast<std::chrono::nanoseconds>(Clock::now()-a).count();}
struct Short:Profile{
    void solve(u x,const Bytes&mask,bool hot,bool fresh){
        auto f=u(active.size());
        limits.clear();seen.clear();last.assign(size,0);
        raw=steps=contacts=slot=0;
        auto position=[&](){
            u a=1+(fresh?contacts:steps);
            if(!hot){
                if(contacts>512)a+=4*(contacts-512);
                if(contacts>4096)a+=12*(contacts-4096);
            }
            return a;
        };
        auto keep=[&](u y){return (mask[y>>3]>>(y&7))&1;};
        while(position()<f){
            u h=x/16;
            if(!last[h]){
                last[h]=1;
                limits.push_back(position());
                seen.push_back(h);contacts++;
            }
            steps++;
            if(position()>=f)break;
            do{x=psi[x];raw++;}while(!keep(x));
            assert(steps<m);
        }
    }
};
struct Port{
    V<Slot> table;
    Bytes occupied,loan;
    u drain=0,peak=0,queue=0,finish=0;
    void run(const Delivery&d,const Demand&a,const V<u>&order){
        table.resize(d.s.size());occupied.assign(d.s.size(),0);
        loan.resize(a.output.size());
        auto f=d.active;
        u sent=0,pos=0;
        auto supply=[&](u count){
            u rest=count;
            while(rest&&sent<2*f){
                auto h=order[sent/2],off=(sent%2)*8;
                assert(!occupied[h]);rest--;
                std::memcpy(table[h].a+off,d.s[h].a+off,32);
                if(off)occupied[h]=1;
                sent++;
            }
            return rest;
        };
        // Bounded queue. Do not merge or drop adjacent output stores.
        std::array<u,4096> pending{};
        u head=0,tail=0,next=0;
        auto pay=[&](u room){
            while(room&&head<tail){
                auto n=pending[head%pending.size()];head++;
                std::memcpy(loan.data()+pos,a.output.data()+pos,n);
                pos+=n;room--;
            }
            return room;
        };
        auto more=[&](u bytes){
            while(bytes){
                auto n=std::min(32u,std::bit_floor(bytes));
                assert(tail-head<pending.size());
                pending[tail%pending.size()]=n;tail++;next+=n;bytes-=n;
            }
            peak=std::max(peak,tail-head);queue=std::max(queue,next-pos);
        };
        u x=d.primary;
        assert(supply(2)==0);
        peak=queue=finish=0;
        for(u i=0;i<d.m;i++){
            auto y=x&address;
            assert(y==d.cursor[i]&&occupied[y/16]);
            // Reserve two on every step. Give output two slots,
            // then let program proceed as long as necessary.
            auto r=supply(2);r+=pay(2);
            r=supply(r+d.ticks[i]-4);
            pay(r);
            if(!finish&&sent==2*f)finish=i+1;
            x=table[y/16].a[y%16];
            more(a.amount[i]);
        }
        drain=tail-head;
        assert(!pay(drain)&&sent==2*f&&(x&address)==d.primary&&next==pos&&loan==a.output);
    }
};
struct Trial{
    Short p;Port check;
    Delivery d;Demand a;BinWriter writer;BinReader reader;
    std::ifstream input,program;
    void run(u i,const Block&z,const Lap&l){
        u n;input.read((char*)&n,4);assert(n==z.n);
        Bytes bits((n+7)/8);input.read((char*)bits.data(),bits.size());assert(input);
        auto start=Clock::now();p.init(z.l,bits);auto load=ns(start);
        d.load(program,i);d.charge(512,8);d.charge(4096,24);
        for(u kind:{0,1,2}){
            if(kind==2)for(auto j:d.first)d.ticks[j]=4;
            start=Clock::now();p.solve(z.p,bits,kind==2,kind==1);auto cuts=p.backward();
            auto identify=ns(start);start=Clock::now();
            writer.run(p,cuts);auto encode=ns(start);start=Clock::now();
            reader.run(writer.stream,p.size,p.active);auto deliver=ns(start);
            a.derive(d,d.ticks);assert(a.output==l.decoded);
            check.run(d,a,reader.order);
            auto work=std::accumulate(d.ticks.begin(),d.ticks.end(),0u);
            std::cout<<i;
            for(u v:{kind,d.m,d.active,p.steps,p.raw,p.contacts,u(cuts.size()-1),
                     u(writer.stream.size()),check.drain,check.peak,check.queue,check.finish,work+check.drain+2})std::cout<<'\t'<<v;
            for(auto v:{load,identify,encode,deliver})std::cout<<'\t'<<v;
            std::cout<<'\n';
        }
    }
};
int main(int argc,char**argv){
    assert(argc==4);
    Trial t;t.input.open(argv[2],std::ios::binary);t.program.open(argv[3],std::ios::binary);
    std::cout<<"i\tkind\tm\tf\tsteps\traw\tcontacts\tgroups\tbytes\tdrain\tpeak\tqueue\tfinish\tpaid\tinit\tidentify\tencode\tread\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){t.run(i,z,l);});
    assert(t.input.peek()==EOF&&t.program.peek()==EOF);
}
