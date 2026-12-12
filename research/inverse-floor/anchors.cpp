#include "anchor.hpp"
using namespace burst;using namespace std;
using Clock=chrono::steady_clock;
wide ns(Clock::duration d){return chrono::duration_cast<chrono::nanoseconds>(d).count();}
struct Audit{
    BranchClock v[3];
    V<u> expected,counts,want;
    wide total=0,split=0,errors=0,bad=0,repeated=0;
    template<int PLAN>
    void go(const Input&s,bool pin,u block,bool ok){
        auto&b=v[PLAN];
        auto start=Clock::now();
        b.prepare<PLAN!=0>(s);
        auto ready=Clock::now();
        b.write<PLAN>();b.finish();
        auto written=Clock::now();
        if constexpr(PLAN)assert(b.parse(counts)==ok&&counts==want);
        auto done=Clock::now();
        assert(b.output==s.truth);
        auto c=b.c;
        if constexpr(PLAN){
            assert(is_sorted(b.marks.rbegin(),b.marks.rend()));
            assert(b.marks.size()==expected.size()&&equal(expected.begin(),expected.end(),b.marks.rbegin()));
            assert(c.marks==c.alarms+c.copied);
            if(PLAN==2)assert(!c.copied&&!c.annotated);
            if(pin)assert(!b.end&&c.marks==b.ord.starts);
        }
        if(pin)cout<<block<<'\t'<<PLAN<<'\t'<<s.n<<'\t'<<s.r.size()<<'\t'<<c.parts-s.r.size()<<'\t'<<b.p.size()<<'\t'
            <<c.lookup<<'\t'<<c.extra<<'\t'<<c.fresh<<'\t'<<c.leaves<<'\t'<<c.defs<<'\t'
            <<c.copies<<'\t'<<c.short_bytes<<'\t'<<c.long_copies<<'\t'<<c.long_bytes<<'\t'<<c.roots<<'\t'
            <<c.alarms<<'\t'<<c.marks<<'\t'<<c.annotated<<'\t'<<c.portions<<'\t'<<c.copied<<'\t'
            <<want.size()<<'\t'<<c.peak<<'\t'<<ns(ready-start)<<'\t'<<ns(written-ready)<<'\t'<<ns(done-written)<<'\n';
    }
    void run(const Input&s,bool pin,u block,u period=0){
        total++;u n=s.n;
        if(!period)period=n;
        repeated+=period!=n;expected.clear();want.clear();
        auto&raw=s.truth;
        for(u i=0;i<n;i++){
            bool hit=true;
            for(u j=1;j<4;j++)if(raw[(i+j)%period]!=raw[i]){hit=false;break;}
            if(hit)expected.push_back(i);
        }
        bool ok=true;
        for(u i=0;i+3<n;i++){
            if(raw[i]!=raw[i+1]||raw[i]!=raw[i+2]||raw[i]!=raw[i+3])continue;
            i+=4;
            if(i==n){ok=false;break;}
            want.push_back(i);
        }
        errors+=!ok;bad+=expected.size()-want.size();
        go<0>(s,pin,block,ok);go<1>(s,pin,block,ok);go<2>(s,pin,block,ok);
        if(pin)assert(ok);
        split+=v[1].c.parts-s.r.size();
    }
};
void tiny(){
    Audit q;
    auto episode=[&](const Bytes&l,bool every){
        Input s;s.n=l.size();
        for(u a:l){
            if(s.r.empty()||b(s.r.back())!=a)s.r.push_back(256+a);
            else s.r.back()+=256;
        }
        V<u>psi(s.n);iota(psi.begin(),psi.end(),0u);
        stable_sort(psi.begin(),psi.end(),[&](u x,u y){return l[x]<l[y];});
        for(u p=0;p<(every?s.n:1u);p++){
            s.p=p;s.truth.clear();
            u x=p,period=0;
            for(u i=0;i<s.n;i++){
                x=psi[x];s.truth.push_back(l[x]);if(!period&&x==p)period=i+1;
            }
            q.run(s,false,0,period);
        }
    };
    for(u z:{2,3})for(u n=1,top=z;n<=(z==2?13:8);n++,top*=z)for(u k=0;k<top;k++){
        Bytes l(n);for(u i=0,a=k;i<n;i++,a/=z)l[i]=b(a%z);
        episode(l,true);
    }
    for(u a=0;a<256;a++)for(u i:{4,5,8,11,500}){
        Bytes l(i,127);l[0]=b(a);episode(l,i<12);
    }
    for(u z:{1,7,15,29})for(u n:{81,333,3101}){
        Bytes l(n);for(u i=0;i<n;i++)l[i]=b(i/z%4);episode(l,false);
    }
    cerr<<"tiny "<<q.total<<" short "<<q.repeated<<" truncations "<<q.errors<<" nonedits "<<q.bad<<" splits "<<q.split<<'\n';
}
int main(int argc,char**argv){
    assert(argc==3);tiny();
    ifstream in(argv[1],ios::binary),ref(argv[2],ios::binary);assert(in&&ref);
    Audit q;u i=0;Input s;
    cout<<"block\tmode\tn\truns\tsplit\tpieces\tlook\textra\tfresh\tleaves\tdefs\tcopies\tshortB\tlong\tlongB\troot\talarms\tmarks\tpositive\tportions\tpropagated\tcounts\tstack\tsetup_ns\twrite_ns\tfinish_ns\n";
    while(s.read(in,ref))q.run(s,true,i++);
    cerr<<"pin "<<q.total<<" short "<<q.repeated<<" truncations "<<q.errors<<" nonedits "<<q.bad<<" splits "<<q.split<<'\n';
    assert(i==431);
}
