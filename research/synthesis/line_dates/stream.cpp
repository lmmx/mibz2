#include "stream.hpp"
using namespace streamproof;
int main(int argc,char**argv){
    if(argc!=3)return 2;
    Engine r;
    Encode env;
    Segments g;
    Weigh weights;
    Input in;
    const V<Pair> empty;
    std::ifstream f(argv[2]);
    std::cout<<"i,b,n,seeds,calls,bytes,top,levels,groups,dates,distinct,two,actual\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){
        emit_runs(z.used,z.symbol,z.p,in);
        g.build(in);weights.build(in,g);assert(weights.valid);
        env.arrange(in,g,weights,empty,false);
        for(u bias:{0,32})for(char method:std::string("OCKABFR")){
            if(bias&&method!='O')continue;
            r.run(env.p,env.leaves[0],weights.exact,bias,method);
            auto z0=r.execute(l.decoded,z.crc);
            // Read Seat D's supplied log only now. Compare every selected time.
            if(!bias){
                auto point=f.tellg();
                launch::Jobs a(f);
                if(method!='R')f.seekg(point);
                assert(u(a.id)==i&&a.q.size()==r.commands.size());
                launch::Clock c;c.run(a,0,method);
                for(u k=0;k<a.q.size();k++){
                    auto e=a.q[k];auto m=r.commands[k];
                    assert(u(e.s)==m.s&&u(e.d)==m.d&&u(e.n)==m.n&&u(e.w)==m.w&&u(e.caller)==m.caller&&u(c.time[k])==m.t);
                }
            }
            if(method!='O')continue;
            std::cout<<i<<','<<bias<<','<<l.decoded.size()<<','<<r.seeds<<','<<r.commands.size()<<','
              <<z0.total<<','<<r.top<<','<<z0.stages<<','<<r.groups<<','<<r.makes<<','<<r.names<<','<<r.two<<','<<z0.actual<<'\n';
        }
    });
}
