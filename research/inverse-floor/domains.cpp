#include "domains.hpp"
using namespace domains;
int main(int argc,char**argv){
    assert(argc==2);std::ifstream in(argv[1],std::ios::binary);
    Delivery d;Square s;Choices c;
    std::cout<<"i\tpower\tmode\tlevel\told\tarcs\tclosed\tcontradiction\trounds\tend\tunresolved\tvol\n";
    for(u i=0;i<431;i++){
        d.load(in,i);
        for(u power:{1u,2u}){
            for(u mode=0;mode<3;mode++){
                s.observation=mode;s.init(d,power);
                bool should_succeed=!(power==2&&mode==0&&i==376);
                if(should_succeed&&s.size>1){
                    wide v=0;bool found=false;
                    for(u t=0;t<10;t++){
                        if(s.trial(v)){found=true;break;}
                        v=s.signature();
                    }
                    assert(found);
                }
                auto live=s.id;
                for(u strength=0;strength<3;strength++){
                    c.run(s,strength);
                    if(should_succeed)c.includes(s);
                    auto z=c.trace.back();
                    if(!z.unresolved&&!c.conflict){
                        c.witness(s);assert(should_succeed&&s.id==live);
                    }
                    assert(c.conflict||z.groups<=s.deferred.size());
                    std::cout<<i<<'\t'<<power<<'\t'<<mode<<'\t'<<strength<<'\t'<<s.deferred.size()<<'\t'<<s.tie.size()
                         <<'\t'<<(!c.conflict&&!z.unresolved)<<'\t'<<c.conflict<<'\t'<<c.trace.size()-1<<'\t'<<z.groups
                         <<'\t'<<z.unresolved<<'\t'<<z.volume<<'\n';
                    if((mode==1&&power==2&&strength==1)||s.deferred.size()){
                        std::cerr<<i<<' '<<power<<' '<<mode<<' '<<strength;
                        for(auto x:c.trace)std::cerr<<" "<<x.unresolved;
                        std::cerr<<"\n";
                    }
                }
            }
        }
    }
}
