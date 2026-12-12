#include "scars_check.hpp"
#include "selfloop.hpp"
#include <functional>
uint64_t persist=0,shorts=0;
void audit(const Dense&d,const Observation&s,const Plan&p){
    V<u> before,lf(d.psi.size());
    for(u j=0;j<lf.size();++j)lf[d.psi[j]]=j;
    u x=0;
    for(u j=0;j<p.g.v.size();++j){
        auto&v=p.g.v[j];
        for(u i=v.out;i<v.end;++i){
            auto q=p.g.r[i];
            for(u k=0;k<q.width;++k,++x)if(q.id!=p.def[j])before.push_back(x);
        }
    }
    assert(before.size()==p.h.mass);
    auto actual=s.cites;
    for(auto&t:actual)t.pos=lf[lf[before[t.pos]]];
    sort(actual.begin(),actual.end());
    assert(actual==d.tags);
}
void episode(V<u>&w,u block,u origin,const Bytes&truth){
    Builder b(w);Net g0(b);Dense d(b);
    u n=b.n;
    for(u m=origin;m<(block?origin+1:n);++m){
        ++marks;Bytes word;V<Start> starts;
        u y=m,period=0;
        for(u j=0;j<n;++j){
            word.push_back(d.f[y]);
            if(y==m&&j&&!period)period=j;
            auto i=lower_bound(d.tags.begin(),d.tags.end(),Start{y,0,0});
            if(i!=d.tags.end()&&i->pos==y)starts.push_back({j,i->a,i->b});
            y=d.psi[y];
        }
        if(block)assert(word==truth);
        Edits ed(n,starts);
        check(word,starts,ed);
        if(!g0.mass){
            assert(d.tags.size()==n&&d.tags==starts);
            constant+=n;
            if(!period)++full;
            if(block){
                assert(n==1);
                cout<<block<<"\t1\t0\t0\t0\t0\t0\t0\t0\t0\t0\t1\t0\t1\t0\t0\t0\t0\t0\t0\n";
            }
            continue;
        }
        auto t=Clock::now();
        Lift one(g0,pin(b,m));Observation s;
        Plan p(one.h,one.pin,nullptr,ref(s));
        auto gross=elapsed(t);
        t=Clock::now();s.finish(g0,p);auto tag=elapsed(t);
        audit(d,s,p);
        auto probes=s.centers;
        Pin cut=p.pin;Net g=move(p.h);
        auto old=g0.mass;
        t=Clock::now();
        u level=1;
        for(;level<4;++level){
            if(g.mass==old){shorts+=probes.size();if(level>1)break;}
            old=g.mass;
            Lift lift(g,cut);
            for(auto&z:probes)lift.locate(g,z);
            Positions q(probes);
            Plan next(lift.h,lift.pin,&q);
            if(level==1)for(auto z:probes){assert(!z.shift);++persist;}
            cut=next.pin;g=move(next.h);
        }
        auto rest=elapsed(t);
        if(period){assert(!block);continue;}
        ++full;
        t=Clock::now();
        auto final=orient(n,g,cut,probes,s.cites);
        Edits calc(n,final);auto fin=elapsed(t);
        assert(final==starts&&ed.valid==calc.valid&&ed.ok==calc.ok&&ed.end==calc.end);
        if(block){
            assert(ed.valid);
            cout<<block<<'\t'<<n<<'\t'<<s.seen<<'\t'<<s.hits<<'\t'<<s.self.size()<<'\t'<<s.loop.size()<<'\t'<<s.n<<'\t'<<s.merges<<'\t'<<s.look<<'\t'<<s.steps<<'\t'<<s.families<<'\t'<<final.size()<<'\t'<<ed.ok.size()<<'\t'<<ed.end<<'\t'<<g.mass<<'\t'<<level<<'\t'<<gross<<'\t'<<tag<<'\t'<<rest<<'\t'<<fin<<'\n';
        }
    }
}
int main(int argc,char**argv){
    assert(argc==3);tiny(2,10);tiny(3,7);handmade();
    cerr<<"tiny marks "<<marks<<" full "<<full<<" constant "<<constant<<" hand "<<hand<<" invalid "<<invalid<<" accepted "<<accepted<<" persisted "<<persist<<" early "<<shorts<<'\n';
    ifstream f(argv[1],ios::binary),y(argv[2],ios::binary);assert(f&&y);
    cout<<"block\tn\tissued\tselfpieces\tself\tloop\tself_mass\tmerge\tlook\tsteps\tfamilies\tstarts\tedits\tend\torder\tlevel\tp1_ns\ttag_ns\tother_ns\tplace_ns\n";
    u block=0;
    while(f.peek()!=EOF){
        V<u>w(read32(f));f.read((char*)w.data(),4*w.size());assert(f);
        u m=read32(y),n=0;for(u q:w)n+=q>>8;
        Bytes raw(n);y.read((char*)raw.data(),n);assert(y);
        episode(w,++block,m,raw);
    }
    assert(y.peek()==EOF&&block==431);
}
