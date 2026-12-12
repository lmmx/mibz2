#include "plan.hpp"
#include "../anonymous/test_tape.hpp"
using namespace predict;
int cases=0;
void run(const ColumnWord& u,int id){
    for(int price:{-16,-8,-24,4,8,12,16,24,32,64,128}){
        predict::Plan v(u,price);Geometry h;h.run(u,v);++cases;
        if(id<0){
            if(price>=0){
                int m=u.runs.size(),mx=0;
                for(int k=0;k<(1<<m);k++){
                    int c=-1,z=0;
                    for(int i=0;i<m;i++)if(k>>i&1){
                        auto t=u.runs[i];z+=t.w-price*(t.a!=c);c=t.a;
                    }
                    mx=std::max(mx,z);
                }
                assert(v.mass-price*v.groups==mx);
            }
            continue;
        }
        std::cout<<id<<','<<u.n<<','<<u.runs.size()<<','<<price<<','<<v.runs<<','<<v.groups<<','<<h.holes<<','<<h.retained<<','<<h.thin<<','<<h.voids<<','<<h.both<<','<<h.ports<<','<<h.enters<<','<<h.exits<<','<<h.nl<<','<<h.nf<<','<<h.nlf<<','<<h.primary<<'\n';
    }
}
int main(int argc,char**argv){
    synthetic([](const Column&c){if(!c.primary&&c.runs.size()<=10)run(ColumnWord::source(make_tape(c)),-1);});
    std::cerr<<cases<<" segmentation trials\n";
    if(argc<2)return 0;
    std::cout<<"block,n,r,cost,matched,groups,holes,m,thin,voids,both,ports,open,close,l,f,joint,primary\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++)run(ColumnWord::source(Tape::load(stem(argv[1],i))),i);
}
