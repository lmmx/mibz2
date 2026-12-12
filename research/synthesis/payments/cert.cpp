#include "certify.hpp"
using namespace paid;
using std::cout;
int main(int argc,char** argv){
    if(argc<2)return 1;
    cout<<"block,same,strict,guard,n,unknown,all,fixed,reserve_global,reserve_upper,delta_global,delta_upper,terms";
    for(auto a:{"delta","reserve","both","cand"})for(auto v:{"many","one","least","calls","read","billed","askbytes"})cout<<","<<a<<"_"<<v;
    cout<<"\n";
    for(int i=0;i<(argc>2?atoi(argv[2]):431);i++){
        auto c=diag::read(stem(argv[1],i));
        if(c.n<4)continue;
        for(bool same:{false,true})for(bool strict:{false,true})for(bool guard:{false,true}){
            Bytes t;Source x(c,same,strict,t,guard);
            Results r;r.compute(x,t,[](int,int,const Poly&){});
            auto& y=r.pay;
            cout<<i<<","<<same<<","<<strict<<","<<guard<<","<<x.n<<","<<t.size()<<","<<r.all.size()<<","<<r.fixed<<","<<y.reserve.vars().size()<<","<<y.reserve.envelope()<<","<<y.delta.vars().size()<<","<<y.delta.envelope()<<","<<y.delta.e.size();
            for(int k=0;k<4;k++){
                Certificate v;
                vector<Poly> p{y.overlap,y.seam};
                if(k==0||k==2)p.push_back(y.delta);
                if(k==1||k==2)p.push_back(y.reserve);
                if(k==3)p.push_back(y.number);
                vector<Z> sizes;
                for(auto& a:p){v.add(a,t);sizes.push_back(a.eval(t));}
                v.solve();
                Reading data;Control asked;
                data.solve(p,[&](int i){assert(!asked.count(i));asked.insert(i);return t.at(i);});
                assert(asked.size()>=v.best.size()&&asked.size()<=v.possible.size());
                for(unsigned i=0;i<p.size();i++)assert(p[i].e.empty()&&p[i].v==sizes[i]);
                Z bill=0;
                for(auto& a:x.q)for(auto w:a)if(asked.count(w.bit))bill+=w.w;
                cout<<","<<v.possible.size()<<","<<v.forced.size()<<","<<v.best.size()<<","<<v.calls<<","<<data.rounds<<","<<data.inspected<<","<<bill;
            }
            cout<<"\n";
        }
    }
}
