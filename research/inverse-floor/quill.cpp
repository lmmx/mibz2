#include "quill.hpp"
using namespace std;using namespace burst;
using Clock=chrono::steady_clock;
wide ns(Clock::duration d){return chrono::duration_cast<chrono::nanoseconds>(d).count();}
int main(int argc,char**argv){
    assert(argc==4);
    ifstream in(argv[1],ios::binary),ref(argv[2],ios::binary);
    ofstream out(argv[3],ios::binary);assert(in&&ref&&out);
    Meridian b;Lexical p;Quill q;Input s;u block=0;
    cout<<"block\tarm\th\trate\tgate\tmode\tn\tstops\tpool\tcommands\tbytes\tpatch\tsetup_ns\tdown_ns\twire_ns\tclass_ns\torder_ns\tselect_ns\tlocate_ns\tissue_ns\n";
    while(s.read(in,ref)){
        u i=0;
        for(u h:{8,6,16}){
            auto a=Clock::now();b.setup<true>(s,h);
            auto c=Clock::now();assert(b.downward());
            auto d=Clock::now();assert(b.immediate());
            auto e=Clock::now();p.prepare(b,true,false,true);
            auto f=Clock::now();assert(q.order(b,p));
            auto g=Clock::now();
            for(bool cover:{false,true}){
                bool rate=h!=16||!cover;
                u gate=h==8?4:(h==6?(cover?24:16):(cover?16:8));
                u mode=cover?(h==8?3:2):1;
                auto l=Clock::now();p.select(rate,gate,cover,mode==3,false);
                auto m=Clock::now();q.prepare(p,cover);
                auto n=Clock::now();q.issue(b,p,cover);
                auto r=Clock::now();q.check(s,b,p);
                q.write(out,++i);
                cout<<block<<'\t'<<i<<'\t'<<h<<'\t'<<rate<<'\t'<<gate<<'\t'<<mode<<'\t'<<s.n<<'\t'
                    <<q.cuts.size()<<'\t'<<q.src.size()<<'\t'<<q.ops.size()<<'\t'<<q.size()<<'\t'<<q.ahead<<'\t'
                    <<ns(c-a)<<'\t'<<ns(d-c)<<'\t'<<ns(e-d)<<'\t'<<ns(f-e)<<'\t'<<ns(g-f)<<'\t'
                    <<ns(m-l)<<'\t'<<ns(n-m)<<'\t'<<ns(r-n)<<'\n';
            }
        }
        block++;
    }
    cerr<<block<<" x6 physical programs checked against raw and BF schedules\n";
    assert(block==431);
}
