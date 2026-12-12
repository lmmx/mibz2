#include "intervalcount.hpp"
using namespace trialcount;
struct IntervalCheck {
    Cyclic z;
    void tiny(){
        u tests=0,all=0,holds=0;
        V<layers::Input> r;
        for(u k:{2u,3u})for(u n=1,max=k;n<=(k==2?14u:9u);n++,max*=k){
            Bytes l(n);V<u> lf(n);
            for(u x=0;x<max;x++){
                std::array<u,256> c{};
                r.clear();
                for(u q=x,i=0;i<n;q/=k,i++){
                    u y=q%k;
                    l[i]=b(y?y==1?10:129:0);c[l[i]]++;
                    if(i&&l[i-1]==l[i])r.back().length++;
                    else r.push_back({1,l[i]});
                }
                std::exclusive_scan(c.begin(),c.end(),c.begin(),0u);
                for(u i=0;i<n;i++)lf[i]=c[l[i]]++;
                z.fill(r);BoundaryCount v(z.q);
                Cover s;
                bool valid=v.decode(s);holds+=valid;
                u p=0,ranges=0;
                for(u i=0;i<n;i++){
                    assert(v.prefix(i)==p);
                    bool same=true;
                    for(u j=0,y=i;j<4;j++,y=lf[y])same&=l[y]==l[i];
                    assert(same==z.has(i));p+=same;
                    if(i&&same&&!z.has(i-1))++ranges;
                    if(valid)assert(same==s.hits(i));
                    tests++;
                }
                assert(v.prefix(n)==p&&valid==(ranges<=1));
                if(v.histogram(s))for(u i=0;i<n;i++)assert(z.has(i)==s.hits(i));
                all++;
            }
        }
        std::cerr<<all<<" unrestricted columns, "<<tests<<" candidates and "<<holds<<" decodable sets\n";
    }
    void test(u i,const Block&a){
        auto r=from(a);z.fill(r);
        BoundaryCount v(z.q);Cover t;
        bool ok=v.histogram(t);
        u hist=v.calls;v.calls=0;
        u p=t.low.right,q=t.upper.left,m=t.upper.right;
        Cover s;
        bool found=v.decode(s);
        assert(found);
        for(u x:z.d){assert(s.hits(x));if(ok)assert(t.hits(x));}
        assert(s.width()==z.d.size()&&(!ok||t.width()==s.width()));
        std::cout<<i;
        for(u e:{a.n,u(z.d.size()),u(v.live.size()),z.q.c[10],z.q.c[11],z.q.c[32],u(ok),p,q,m,s.low.right,s.upper.left,s.upper.right,hist,v.calls})std::cout<<'\t'<<e;
        std::cout<<'\n';
    }
};
int main(int argc,char**argv){
    assert(argc==2);IntervalCheck t;t.tiny();
    std::cout<<"i\tn\tevents\tlive\tc10\tc11\tc32\tok\tp\tq\tm\tprefix\tstart\tend\thist\tsearch\n";
    each(argv[1],[&](u i,const Block&z,const Lap&,const Bytes&){t.test(i,z);});
}
