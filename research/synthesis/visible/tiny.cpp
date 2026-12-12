#include "image.hpp"
#include <random>
using namespace exposed;
using std::cout;
long total=0,maps=0,plans=0,readers=0,better=0,smaller=0,examined=0;
void test(const Column& c){
    ++total;
    auto o=diag::Dense(c);if(o.period!=c.n)return;
    Order q;q.load(c);Builder u(q);u.build(false,1);
    Mesh t(u);Model m(t);
    if(m.size()>12)return;
    auto answer=o.scalar(c.primary);
    ++maps;
    Reduction h(m);h.settle();h.split();
    Price best=INF,all=INF;
    for(int a=0;a<1<<m.size();++a){
        Bytes y(m.size());
        bool compatible=true,redundant=false;
        for(int i=0;i<m.size();i++){
            y[i]=(a>>i)&1;
            compatible&=h.lo[i]<=y[i]&&y[i]<=h.hi[i];
        }
        auto z=m.apply(y);++plans;
        if(compatible){++examined;best=std::min(best,z.cost);}
        all=std::min(all,z.cost);
        for(int i=0;i<m.size();i++){
            y[i]^=1;
            auto a2=m.apply(y);
            assert((y[i]?1:-1)*(z.cost-a2.cost)==m.gain(z,i));
            redundant|=!y[i]&&z.reach[i]==0;
            y[i]^=1;
        }
        if(!redundant&&(maps%13==0||c.n<=10)){
            Image v;v.compile(u,t,y,z);
            assert(v.read()==answer);
            ++readers;
        }
    }
    assert(best==all);
    better+=all<t.optimum({}).first.score({});
    smaller+=h.free<t.size();
}
int main(){
    diag::synthetic(test);
    std::mt19937 rng(75942);
    for(int i=0;i<3000;i++){
        Bytes v;
        while(int(v.size())<45)v.insert(v.end(),1+rng()%9,Byte(rng()%3));
        test(diag::encode(v));
    }
    cout<<"examples "<<total<<" valid "<<maps<<" plans "<<plans<<" reduced "<<examined<<" smaller "<<smaller<<" read "<<readers<<" improve "<<better<<"\n";
}
