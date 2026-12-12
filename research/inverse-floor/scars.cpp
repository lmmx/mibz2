#include "scars_check.hpp"
void episode(V<u>&w,u block,u origin,const Bytes&truth){
    auto t=Clock::now();
    Builder b(w);
    while(b.k<3)b.advance();
    u old=b.circuits.size();b.advance();
    auto q0=elapsed(t);
    t=Clock::now();Scars s(b,old);auto tag=elapsed(t);
    t=Clock::now();while(b.k<8)b.advance();auto q1=elapsed(t);
    Dense oracle(b);
    assert(oracle.tags==s.value);
    constant+=s.retired;
    u n=b.n;
    for(u m=origin;m<(block?origin+1:n);++m){
        ++marks;
        Bytes raw;V<Start> actual;
        V<u> ord(n,none);
        u y=m;
        for(u j=0;j<n;++j){
            if(ord[y]==none)ord[y]=j;
            raw.push_back(oracle.f[y]);
            auto h=lower_bound(s.rows.begin(),s.rows.end(),y);
            if(h!=s.rows.end()&&*h==y){
                auto z=s.value[h-s.rows.begin()];
                actual.push_back({j,z.a,z.b});
            }
            y=oracle.psi[y];
        }
        if(block)assert(raw==truth);
        Edits ref(n,actual);
        check(raw,actual,ref);
        if(find(ord.begin(),ord.end(),none)!=ord.end()){assert(!block);continue;}
        ++full;
        t=Clock::now();Marks pins(b,s.rows);auto project=elapsed(t);
        t=Clock::now();Book x(b,m,4,&pins.pin);auto book=elapsed(t);
        t=Clock::now();Located out(x,s,pins);Edits ed(n,out.sorted);auto place=elapsed(t);
        for(u i=0;i<s.rows.size();++i)assert(out.byrow[i].pos==ord[s.rows[i]]);
        assert(out.sorted==actual&&ed.ok==ref.ok&&ed.valid==ref.valid&&ed.end==ref.end);
        if(block){
            assert(ed.valid);
            cout<<block<<'\t'<<n<<'\t'<<s.probes<<'\t'<<s.visits<<'\t'<<s.cuts.size()<<'\t'<<s.rows.size()<<'\t'<<ed.ok.size()<<'\t'<<ed.end<<'\t'<<x.graph.mass<<'\t'<<q0<<'\t'<<q1<<'\t'<<tag<<'\t'<<project<<'\t'<<book<<'\t'<<place<<'\n';
        }
    }
}
int main(int argc,char**argv){
    assert(argc==3);tiny(2,10);tiny(3,7);handmade();
    cerr<<"tiny marks "<<marks<<" full projected "<<full<<" old constant "<<constant<<" hand "<<hand<<" invalid "<<invalid<<" accepted "<<accepted<<'\n';
    ifstream f(argv[1],ios::binary),y(argv[2],ios::binary);assert(f&&y);
    cout<<"block\tn\tprobes\tvisits\tgroups\tstarts\tedits\tend\torder\tu0_ns\tu1_ns\ttag_ns\tmark_ns\tbook_ns\tplace_ns\n";
    u block=0;
    while(f.peek()!=EOF){
        V<u>w(read32(f));f.read((char*)w.data(),4*w.size());assert(f);
        u m=read32(y),n=0;for(u q:w)n+=q>>8;
        Bytes raw(n);y.read((char*)raw.data(),n);assert(y);
        episode(w,++block,m,raw);
    }
    assert(y.peek()==EOF&&block==431);
}
