#include "rendezvous.hpp"
using namespace burst;using namespace std;
using Clock=chrono::steady_clock;
wide ns(Clock::duration t){return chrono::duration_cast<chrono::nanoseconds>(t).count();}
struct Audit{
    Ink q;Descent z;
    Meet<false> plain;Meet<true> compact;
    V<u> lf,slot,rank,origin,back;
    Bytes l;
    wide done=0,matched=0,confirmed=0;
    bool prepare(Input&s,bool pin){
        lf.clear();l.clear();array<u,256> tot{};
        for(u v:s.r){l.insert(l.end(),v>>8,b(v));tot[b(v)]+=v>>8;}
        exclusive_scan(tot.begin(),tot.end(),tot.begin(),0u);
        for(auto y:l)lf.push_back(tot[y]++);
        u i=s.p,n=0;
        if(!pin)s.truth.resize(s.n);
        do{
            if(pin)assert(s.truth[s.n-n-1]==l[i]);
            else s.truth[s.n-n-1]=l[i];
            i=lf[i];n++;
        }while(i!=s.p);
        return n==s.n;
    }
    template<bool P>
    void verify(Meet<P>&a,const Input&s){
        slot.assign(q.n,inf);origin.resize(q.n);
        for(u j=0;j<q.p.size();j++){
            auto x=q.p[j];fill_n(origin.begin()+x.from,x.w,j);
        }
        // Recover arbitrary row roots from the true LF turn. No use
        // of paid interval widths or surviving masks.
        u p=s.p,steps=0;
        do{
            auto&t=q.p[origin[p]];u start=p;
            u w=t.a==256?1:t.len;
            assert(w>0&&steps+w<=q.n);
            for(u j=0;j<w;j++)p=lf[p];
            assert(slot[p]==inf);slot[p]=start;steps+=w;
        }while(p!=s.p);assert(steps==q.n);
        rank.resize(s.n+1);u mass=0;
        for(u i=0;i<q.n;i++){
            assert(a.b.live(i)==(slot[i]!=inf));
            assert(a.b.rank(i)==mass);rank[i]=mass;mass+=slot[i]!=inf;
        }
        assert(a.b.rank(q.n)==mass&&mass==a.m&&rank[s.p]==a.mark);
        for(u i=0;i<q.n;i++)if(slot[i]!=inf){
            auto v=a.edge[rank[i]];
            auto y=slot[i];assert(v.dest==rank[y]);
            assert(v.key<=256?l[y]+1u==v.key:a.name.at(v.key-257)==origin[y]);
        }
        u y=a.mark,at=0;
        for(u i=0;i<a.m;i++){
            assert(!i||y!=a.mark);
            auto t=a.edge[y];y=t.dest;
            if(t.key<=256)assert(s.truth.at(at++)==t.key-1);
            else{
                auto r=q.p[a.name.at(t.key-257)];
                assert(r.len+at<=s.n);
                assert(!memcmp(z.pool.data()+r.start,s.truth.data()+at,r.len));at+=r.len;
            }
        }
        assert(at==s.n&&y==a.mark);
        ++done;matched+=mass;confirmed+=q.n;
    }
    template<bool P>
    void pass(Meet<P>&a,const Input&s,u h,u block,bool pin){
        auto begin=Clock::now();grouped(q,s,h);
        auto pre=Clock::now();a.init(q);z.order(q,h+1);assert(z.compile<true>(q,a));
        auto made=Clock::now();a.b.index(s.n);
        auto rank=Clock::now();a.template issue<false>();
        auto issued=Clock::now();verify(a,s);
        auto before=Clock::now();auto scans=a.b.scans;
        u plain=a.plain,groups=a.groups;
        a.reset();a.template issue<true>();
        auto second=Clock::now();verify(a,s);
        auto width=std::bit_width(a.m-1)+std::bit_width(256+a.active);
        assert(a.plain==plain&&a.groups==groups);
        if(pin)cout<<block<<'\t'<<h<<'\t'<<P<<'\t'<<q.n<<'\t'<<q.m<<'\t'<<a.m<<'\t'
            <<z.c.wide<<'\t'<<z.c.equal<<'\t'<<a.b.changes<<'\t'<<a.active<<'\t'<<a.whole<<'\t'
            <<a.partial<<'\t'<<a.frags<<'\t'<<plain<<'\t'<<groups<<'\t'<<scans<<'\t'<<width<<'\t'
            <<a.b.bytes()<<'\t'<<a.b.capacity()<<'\t'<<ns(pre-begin)<<'\t'<<ns(made-pre)<<'\t'
            <<ns(rank-made)<<'\t'<<ns(issued-rank)<<'\t'<<ns(second-before)<<'\n';
    }
    void run(const Input&s,u h,u k,bool pin){pass(plain,s,h,k,pin);pass(compact,s,h,k,pin);}
    void report(){cerr<<"layouts "<<done<<" true LF matches "<<matched<<" raw positions "<<confirmed<<"\n";}
};
void tiny(){
    Audit v;
    for(u z:{2,3})for(u n=1,top=z;n<=(z==2?13:8);n++,top*=z)for(u k=0;k<top;k++){
        Input s;s.n=n;
        for(u i=0,t=k;i<n;i++,t/=z){
            auto a=t%z;
            if(i&&b(s.r.back())==a)s.r.back()+=256;
            else s.r.push_back(256+a);
        }
        if(!v.prepare(s,false))continue;
        for(u p=0;p<n;p++){
            s.p=p;assert(v.prepare(s,false));
            for(u h:{1,2,4})v.run(s,h,0,false);
        }
    }
    // Mandatory carry across words and directory buckets.
    for(u n:{63,64,65,511,512,513,899999,900000}){
        Input s;s.n=n;s.r={256+1,256*(n-1)};
        assert(v.prepare(s,false));v.run(s,1,0,false);
    }
    v.report();
}
int main(int argc,char**argv){
    assert(argc==3);tiny();
    ifstream in(argv[1],ios::binary),ref(argv[2],ios::binary);assert(in&&ref);
    Input s;u block=0;Audit v;
    cout<<"block\th\tpacked\tn\tnarrow\tvisits\tproper\tequal\tchanges\tactive\twhole\tpartial\tfrags\tplain\tgroups\tscans\tbits\tindex\tcapacity\tsetup_ns\tsweep_ns\trank_ns\tissue_ns\tsingle_ns\n";
    while(s.read(in,ref)){
        assert(v.prepare(s,true));for(u h:{1,2,4,8,16})v.run(s,h,block,true);
        ++block;
    }
    v.report();assert(block==431);
}
