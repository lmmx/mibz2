#include "firstwrite.hpp"
using namespace burst;using namespace std;
using Clock=chrono::steady_clock;
template<bool LEAVES>
void check(Ink&q,const Input&s,u h,const Frame*f=nullptr,const Trace*t=nullptr){
    q.setup<true>(s,h);q.write<LEAVES>();
    q.verify(s,f,t);
    if(!h){q.finish();assert(!memcmp(q.output.data(),s.truth.data(),s.n));}
}
Input arbitrary(const Bytes&l,u p){
    Input s;s.n=l.size();s.p=p;
    for(u a:l){
        if(s.r.empty()||(s.r.back()&255)!=a)s.r.push_back(256+a);
        else s.r.back()+=256;
    }
    V<u>psi(s.n);iota(psi.begin(),psi.end(),0u);
    stable_sort(psi.begin(),psi.end(),[&](u a,u b){return l[a]<l[b];});
    for(u i=0;i<s.n;i++){p=psi[p];s.truth.push_back(l[p]);}
    return s;
}
void tiny(){
    u cases=0;Ink a;
    for(u z:{2,3})for(u n=1,end=z;n<=(z==2?10:7);n++,end*=z)for(u value=0;value<end;value++){
        Bytes l(n);for(u i=0,x=value;i<n;i++,x/=z)l[i]=x%z;
        for(u p=0;p<n;p++){
            auto s=arbitrary(l,p);
            for(u h:{0,1,2,4,16}){
                check<true>(a,s,h);check<false>(a,s,h);cases++;
            }
        }
    }
    cerr<<cases<<" tiny pairs\n";
    for(u n:{2,13,299,1047,899981}){
        Bytes l(n);l[0]=255;
        auto s=arbitrary(l,0);check<true>(a,s,0);
        cerr<<"shift n "<<n<<" look "<<a.c.look<<" copies "<<a.c.copies<<" max "<<a.c.max_copy<<" depth "<<a.c.depth<<'\n';
        if(n>2)assert(a.c.copies==n-2);
    }
    for(u z:{1,7,23,101})for(u n:{81,333,3101}){
        Bytes l(n);for(u i=0;i<n;i++)l[i]=b(i/z%4);
        for(u p:{0u,n/2,n-1}){auto s=arbitrary(l,p);
            for(u h:{0,1,4,16}){check<false>(a,s,h);check<true>(a,s,h);}
        }
    }
}
template<bool LEAVES>
void report(Ink&a,const Input&s,u h,u block){
    auto start=Clock::now();
    a.setup<false>(s,h);
    auto ready=Clock::now();
    a.write<LEAVES>();
    if(!h)a.finish();
    auto stop=Clock::now();
    auto t=chrono::duration_cast<chrono::nanoseconds>(ready-start).count();
    auto w=chrono::duration_cast<chrono::nanoseconds>(stop-ready).count();
    if(!h)assert(!memcmp(a.output.data(),s.truth.data(),a.n));
    auto c=a.c;
    cout<<block<<'\t'<<h<<'\t'<<LEAVES<<'\t'<<s.n<<'\t'<<a.m<<'\t'<<a.p.size()<<'\t'<<a.bands.size()<<'\t'
        <<c.symbols<<'\t'<<c.leaves<<'\t'<<c.definitions<<'\t'<<c.copies<<'\t'<<c.short_copies<<'\t'
        <<c.short_bytes<<'\t'<<c.long_bytes<<'\t'<<c.max_copy<<'\t'<<c.depth<<'\t'<<c.look<<'\t'
        <<c.search<<'\t'<<a.capacity()<<'\t'<<t<<'\t'<<w<<'\n';
}
int main(int argc,char**argv){
    tiny();
    assert(argc==3);ifstream in(argv[1],ios::binary),ref(argv[2],ios::binary);
    assert(in&&ref);
    Input s;u block=0;Ink guard,a,b,c;
    cout<<"block\th\tleaf\tn\tm\tpieces\tbands\tsymbols\tleaves\tdefs\tcopies\tshort\tshortB\tlongB\tmaxcopy\tdepth\tlook\textra\tcapacity\tsetup_ns\twrite_ns\n";
    while(s.read(in,ref)){
        report<true>(a,s,0,block);report<false>(b,s,0,block);
        report<true>(c,s,16,block);
        check<false>(guard,s,0);check<true>(guard,s,0);
        Frame f(s,16);Trace t(f,s.truth);
        check<true>(guard,s,16,&f,&t);
        assert(guard.bands.size()==c.bands.size()&&guard.end==c.end);
        assert(!memcmp(guard.output.data()+guard.end,c.output.data()+c.end,c.n-c.end));
        block++;
    }
    cerr<<block<<" checked\n";
}
