#include "difference.hpp"
using namespace std;using namespace burst;
using Clock=chrono::steady_clock;
wide ns(Clock::duration d){return chrono::duration_cast<chrono::nanoseconds>(d).count();}
struct Audit {
    Ink q;Descent z;
    V<u> lf,origin,left,right,visible,residual,rank,truth;
    Bytes l;
    Project<0> dense;Project<4> sparse;Project<6> slabs;
    wide done=0,checks=0,words=0;
    bool prepare(Input&s,bool pin){
        l.clear();lf.clear();array<u,256> freq{};
        for(u v:s.r){l.insert(l.end(),v>>8,b(v));freq[b(v)]+=v>>8;}
        exclusive_scan(freq.begin(),freq.end(),freq.begin(),0u);
        for(u x:l)lf.push_back(freq[x]++);
        u p=s.p,j=0;
        if(!pin)s.truth.resize(s.n);
        do{
            if(pin)assert(s.truth[s.n-j-1]==l[p]);
            else s.truth[s.n-j-1]=l[p];
            p=lf[p];j++;
        }while(p!=s.p);
        return j==s.n;
    }
    void prove(const Input&s,const Order&o){
        u n=q.n;
        origin.resize(n);left.assign(n,0);right.assign(n,0);
        rank.assign(n,inf);visible.clear();truth.assign(n,inf);residual.clear();
        for(u i=0;i<q.p.size();i++){
            auto t=q.p[i];
            fill_n(origin.begin()+t.from,t.w,i);
            for(u j=0;j<o.remaining[i];j++)residual.push_back(t.a==256?t.to+1:i+257);
        }
        u p=s.p,j=0;
        do{
            auto i=origin[p];auto t=q.p[i];u w=t.a==256?1:t.len;
            u name=t.a==256?t.to+1:i+257;
            assert(!left[p]&&w&&j+w<=n);left[p]=name;u start=p;
            for(u k=0;k<w;k++){
                if(t.a<256)assert(l[p]==z.pool[t.start+w-k-1]);
                else assert(l[p]==t.to);
                assert(l[p]==s.truth[n-j-1]);
                p=lf[p];j++;
            }
            if(t.a<256)assert(p==t.to+start-t.from);
            assert(!right[p]);right[p]=name;truth[start]=p;
        }while(p!=s.p);
        assert(j==n);
        for(u x=0;x<n;x++){
            assert(bool(left[x])==bool(right[x]));
            if(left[x]){
                rank[x]=visible.size();visible.push_back(x);
                assert(left[x]==residual[rank[x]]);
            }
        }
        assert(visible.size()==o.m&&o.m==residual.size()&&rank[s.p]==o.mark);
        // Independent stable matching of both compressed name lists.
        V<u> head(q.p.size()+257,inf),next(o.m,inf);
        for(u k=o.m;k>0;){
            u x=residual[--k];next[k]=head[x];head[x]=k;
        }
        u at=0;
        for(auto r:o.f)for(u j=0;j<r.n;j++){
            auto x=r.start+j;assert(x==visible.at(at)&&right[x]==r.key);
            u a=head.at(r.key);assert(a!=inf&&truth[visible[a]]==x);
            head[r.key]=next[a];++at;
        }
        assert(at==o.m);checks+=at;words+=o.letters;
    }
    template<u S>void pass(Project<S>&d,const Input&s,u h,bool pin,u block){
        auto t=Clock::now();grouped(q,s,h);
        auto a=Clock::now();d.init(q);
        auto b=Clock::now();z.order(q,h+1);
        assert(z.compile<true>(q,d));
        auto c=Clock::now();d.collect(q,z);auto e=Clock::now();
        assert(d.d.rows==d.m&&d.d.issued==2*(d.gaps+z.c.strict+z.c.wide));
        if constexpr(!S)prove(s,d);
        else{
            assert(d.f.size()==dense.f.size()&&d.remaining==dense.remaining&&d.m==dense.m&&d.mark==dense.mark);
            for(u i=0;i<d.f.size();i++){
                auto x=d.f[i],y=dense.f[i];assert(x.start==y.start&&x.n==y.n&&x.key==y.key);
            }
        }
        ++done;
        auto&w=d.d;
        if(pin)cout<<block<<'\t'<<h<<'\t'<<S<<'\t'<<q.n<<'\t'<<q.m<<'\t'<<d.m<<'\t'
            <<z.c.strict<<'\t'<<z.c.wide<<'\t'<<d.gaps<<'\t'<<d.active<<'\t'<<d.letters<<'\t'
            <<d.f.size()<<'\t'<<d.runs<<'\t'<<w.issued<<'\t'<<w.touched<<'\t'<<w.changed<<'\t'
            <<w.slabs<<'\t'<<w.bytes(s.n)<<'\t'<<4*(w.regs.capacity()+w.slot.capacity())+sizeof(typename Delta<S>::Mask)*w.mask.capacity()
            <<'\t'<<ns(a-t)<<'\t'<<ns(b-a)<<'\t'<<ns(c-b)<<'\t'<<ns(e-c)<<'\n';
    }
    void run(const Input&s,u h,bool pin,u block){
        pass(dense,s,h,pin,block);
        pass(sparse,s,h,pin,block);
        pass(slabs,s,h,pin,block);
    }
    void report(){cerr<<"layouts "<<done<<" dense stable matches "<<checks<<" active dictionary inspected "<<words<<"\n";}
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
            for(u h:{1,2,4})v.run(s,h,false,0);
        }
    }
    v.report();
}
int main(int argc,char**argv){
    assert(argc==3);tiny();ifstream in(argv[1],ios::binary),ref(argv[2],ios::binary);assert(in&&ref);
    Audit v;u block=0;Input s;
    cout<<"block\th\tshift\tn\tnarrow\tvisits\theads\tproper\tentrances\tactive\tletters\tfrag\truns\tupdates\ttouched\tchanged\tslabs\tindexed\tcapacity\tprep_ns\tinit_ns\tsweep_ns\tcollect_ns\n";
    while(s.read(in,ref)){
        assert(v.prepare(s,true));for(u h:{1,2,4,8,16})v.run(s,h,true,block);
        ++block;
    }
    v.report();assert(block==431);
}
