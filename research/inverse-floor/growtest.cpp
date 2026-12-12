#include "growing.hpp"
#include "leafcheck.hpp"
using namespace growing;
struct Exercises{
    std::mt19937 gen{7139524};
    u pick(u n){return gen()%n;}
    Source s;
    Walk<false,16> x;
    Walk<true,16> y;
    Direct d;
    u tests=0,empty=0,blocked=0,seams=0;
    Bytes out;
    bool expand(){
        V<u> v;
        for(auto&t:s.v){
            u width=t.xwidth&Source::low;
            for(u i=0;i<width;i++)v.push_back(u(&t-s.v.data()));
        }
        assert(v.size()==s.n);
        u z=s.order.front().first;
        Bytes seen(s.n);out.clear();
        for(u i=0;i<s.n;i++){
            if(seen[z])return false;
            seen[z]=1;
            auto&r=s.v[v[z]];
            out.insert(out.end(),r.xwidth>>24,b(r.to>>24));
            z=z-(r.from&Source::low)+(r.to&Source::low);
        }
        assert(z==s.order.front().first);
        std::reverse(out.begin(),out.end());s.size=out.size();
        return true;
    }
    void trial(u k,u stride){
        u crc=~0u;
        for(auto a:out)crc=feed(crc,a);
        auto test=[&](auto&q,u n,u step){
            q.init(s,n,step);q.run();
            assert(q.check()==~crc);
            Bytes v;
            q.each([&](const b*p,u h){v.insert(v.end(),p,p+h);});
            assert(v==out);
            return q.sum();
        };
        auto sum=test(d,1,0);
        assert(sum==test(x,k,stride)&&sum==test(y,k,stride));
        assert(x.rounds==y.rounds&&x.waits==y.waits);
        tests++;empty+=!s.size;blocked+=x.waits;seams+=y.info().cross;
    }
    void run(){
        V<u> ids,unit;
        for(u j=0;j<45000;j++){
            s.v.clear();s.n=0;ids.clear();unit.clear();
            for(u i=0,m=1+pick(50);i<m;i++){
                u width=i&&pick(3)?1+pick(10):1;
                if(width==1)unit.push_back(i);
                u n=j%13?(pick(3)?pick(9):pick(256)):0;
                s.v.push_back({width|(n<<24),s.n,pick(256)<<24,inf});
                s.n+=width;ids.push_back(i);
            }
            auto&primary=s.v[unit[pick(unit.size())]];
            primary.cut=0;s.order={{primary.from,0}};
            std::shuffle(ids.begin(),ids.end(),gen);
            u r=0;
            for(u i:ids){
                auto&t=s.v[i];t.to|=r;r+=t.xwidth&Source::low;
            }
            if(expand())trial(1+pick(16),1<<pick(6));
        }
        // One marked orbit visiting the two offsets of the same
        // length-40,000 body, with upper mass and length bits live.
        for(u n:{0,1,11}){
            s.v.clear();s.n=80001;s.order={{0,0}};
            s.v.push_back({1|(n<<24),0,2,0});
            for(u i=1;i<s.n;i+=2)s.v.push_back({2|(n<<24),i,((i+2)%s.n)|(u(b(i))<<24),inf});
            assert(expand());trial(8,1);
        }
        assert(tests>=2000&&blocked&&seams&&empty);
        std::cerr<<"single orbit systems "<<tests<<" empty "<<empty<<" waits "<<blocked
                 <<" crossing long copies "<<seams<<"\n";
    }
};
int main(){SmallPool p;p.all();Exercises t;t.run();}
