#include "single.hpp"
using namespace single;
struct Tests{
    Source s;Directory dir;Machine machine;Encode e;
    u state=4291391;
    u pick(u mx){state=state*1664525+1013904223;return (state>>5)%mx;}
    u n=0,sets=0,over=0,fits=0;
    wide seen=0,orders=0;
    void verify(){
        dir.build(s);++sets;
        u v=0,w=0;
        for(u i=0;i<s.v.size();i++){
            u len=s.v[i].xwidth&Source::low;
            u id=len==1?v++:Directory::widthBase+w++;
            for(u j=0;j<len;j++){
                u x=(s.v[i].from&Source::low)+j;seen++;
                assert(dir.before(x)==i&&dir.id(x)==id);
            }
        }
        assert(v==dir.ones&&w==dir.wides);
    }
    void ranks(){
        for(u i=1;i<=17;i++)for(u mask=0;mask<(1u<<(i-1));mask++){
            s.v.clear();s.n=i;
            for(u j=0,p=0;j<i;j++)if(j+1==i||((mask>>j)&1)){
                s.v.push_back({j+1-p,p,0,inf});p=j+1;
            }
            verify();
        }
        for(u i=0;i<1024;i++){
            s.v.clear();s.n=i<512?i+1:100000+pick(800000);
            for(u j=0;j<s.n;){
                u n=std::min(s.n-j,1+pick((i&1)?16:1024));
                s.v.push_back({n,j,0,inf});j+=n;
            }
            verify();
        }
        for(u kind=0;kind<3;kind++){
            s.v.clear();u w=kind==0?1:kind==1?2:65533;
            s.n=kind==0?262144:kind==1?131072:w;
            for(u j=0;j<s.n;j+=w)s.v.push_back({w|(1u<<24),j,j,inf});
            verify();assert(!machine.bind<Machine::Rank>(s,e));over++;
        }
    }
    template<Machine::Method M>void compare(const Source&q,const Encode&ref){
        assert(machine.bind<M>(q,e));
        for(auto&t:q.v){
            auto y=t.to&Source::low,id=machine.map.id(t.from&Source::low);u step;
            if(id<Machine::base){
                step=machine.narrow[id];
                if((step&Machine::low)>=Machine::extra)step=machine.tails[step&0xfffff].step;
            }else step=machine.widecode[id-Machine::base].step;
            assert(machine.key<M>(step)==machine.point(y));
        }
        assert(machine.run<M>(e));
        assert(e.output==ref.output&&e.slots.size()==ref.slots.size());
        for(u j=0;j<e.slots.size();j++){
            auto&a=e.slots[j];auto&b=ref.slots[j];
            assert(a.raw==b.raw&&a.at==b.at&&a.n==b.n&&a.next==b.next);
        }
        orders++;
    }
    void small(){
        Input t;Segments g;Weigh w;Encode ref;Source q;
        for(u m:{2,3})for(u j=1,end=m;j<=(m==2?13:8);j++,end*=m)
            for(u code=0;code<end;code++){
                t.n=j;t.r.clear();
                for(u k=0,h=code;k<j;k++,h/=m){
                    u a=h%m;
                    if(t.r.empty()||b(t.r.back())!=a)t.r.push_back(a);
                    t.r.back()+=256;
                }
                g.build(t);u y=g.psi(0),r=1;
                while(y){y=g.psi(y);r++;}
                if(r!=j)continue;
                for(t.p=0;t.p<j;t.p++){
                    assert(w.certify(t,g));
                    if(!w.valid)continue;
                    ref.arrange(t,g,w,{});
                    q.load(ref,g);assert(ref.render(false));
                    compare<Machine::Rank>(q,ref);
                    compare<Machine::Cursor>(q,ref);
                    compare<Machine::Bind>(q,ref);
                    compare<Machine::Cached>(q,ref);
                    fits++;
                }
            }
    }
};
int main(){
    Tests t;t.ranks();t.small();
    std::cout<<"rank partitions "<<t.sets<<" addresses "<<t.seen<<" rejected "<<t.over
        <<" valid rotations "<<t.fits<<" layouts "<<t.orders<<'\n';
}
