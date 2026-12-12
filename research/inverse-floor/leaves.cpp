#include "sparse.hpp"
#include <chrono>
#include <fstream>
using namespace chains;
using namespace std;
using Clock=chrono::steady_clock;
using U=uint64_t;
u read32(istream&f){u x;f.read((char*)&x,4);assert(f);return x;}
U elapsed(Clock::time_point t){
    return chrono::duration_cast<chrono::nanoseconds>(Clock::now()-t).count();
}
struct Final{
    u root=0,shift=0;
    V<U> paths,starts;
    Final(const Book&b,const Scars&s,const Marks&m){
        shift=b.mark.shift%b.n;
        if(b.shut){assert(m.pin.empty()&&b.shut==b.n);return;}
        auto&g=b.graph;
        assert(g.mass<=65535&&g.a.size()<=65535);
        Link t(g);Prev rev(g,t);assert(s.rows==m.row&&m.pin.size()==s.rows.size());
        root=g.v[b.mark.at].base+b.mark.pos;
        V<pair<u,U>> q;
        for(u j=0;j<m.pin.size();++j){
            auto p=rev.advance(m.pin[j],0);
            auto e=s.value[j];
            q.emplace_back(p.from,(U(p.offset)<<16)|(U(e.a)<<8)|e.b);
        }
        sort(q.begin(),q.end());
        u i=0;
        for(auto e:t.slots){
            while(i<q.size()&&q[i].first==paths.size()){starts.push_back(q[i].second);++i;}
            paths.push_back((U(i)<<32)|(e.label<<16)|e.next);
        }
        assert(i==q.size());
    }
};
void put(ostream&f,u x){f.write((char*)&x,4);}
template<class T>void save(ostream&f,const V<T>&v){
    put(f,v.size());
    if(!v.empty())f.write((char*)v.data(),sizeof(T)*v.size());
}
struct Packed{
    Bytes body;
    V<V<U>> levels;
    U paid=0,visits=0,leaf=0,fills=0,size=0,head=0;
    Packed(const Book&x,const Final&z,u d){
        if(x.shut){body.assign(x.lf.rbegin(),x.lf.rend());}
        else{
            body.resize(32);
            d=min(d,x.rounds);
            for(u l=d;l<=x.rounds;++l){
                levels.emplace_back();auto&v=levels.back();
                auto&source=x.layers[l].cell;
                v.reserve(source.size());
                u j=0;
                for(auto a:source){
                    ++paid;visits+=a.width;
                    u offset=a.start;
                    if(l==d){
                        offset=body.size();x.emit(l,j,body);
                        assert(body.size()==offset+a.len);
                        leaf+=a.width;fills+=uint64_t(chunks(a.len))*a.width;
                    }
                    ++j;u next=(a.next==none?(1u<<20)-1:a.next);
                    assert(offset<(1u<<20)&&a.len>0&&a.len<(1u<<20)&&next<(1u<<20));
                    assert(a.next==none||next+1<(1u<<20));
                    v.push_back(offset|(U(a.len)<<20)|(U(next)<<40));
                }
            }
        }
        head=28+4*levels.size();
        size=head+body.size()+8*(paid+z.paths.size()+z.starts.size());
    }
    void send(ostream&f,const Book&x,const Final&z)const{
        auto here=f.tellp();put(f,x.n);put(f,z.root);put(f,z.shift);
        save(f,body);put(f,levels.size());
        for(auto&v:levels)save(f,v);
        save(f,z.paths);save(f,z.starts);
        assert(f&&U(f.tellp()-here)==size);
    }
};
int main(int argc,char**argv){
    assert(argc==4);
    ifstream f(argv[1],ios::binary),y(argv[2],ios::binary);ofstream out(argv[3],ios::binary);assert(f&&y&&out);
    cout<<"block\tn\td\troot\tshift\torder\ttags\tlayers\tlabels\tbody\theader\tbytes\tvisits\tleaf\twrites\tu_ns\ttag_ns\tlate_ns\tbook_ns\theader_ns\tlower_ns\texport_ns\n";
    u i=0;
    while(f.peek()!=EOF){
        ++i;V<u>w(read32(f));f.read((char*)w.data(),4*w.size());assert(f);
        u m=read32(y);
        auto t=Clock::now();Builder b(w);while(b.k<3)b.advance();
        u old=b.circuits.size();b.advance();auto u0=elapsed(t);
        t=Clock::now();Scars s(b,old);auto tag=elapsed(t);
        t=Clock::now();while(b.k<8)b.advance();auto total=u0+elapsed(t);
        t=Clock::now();Marks marks(b,s.rows);auto late=elapsed(t);
        t=Clock::now();Book x(b,m,4,&marks.pin);auto book=elapsed(t);
        t=Clock::now();Final z(x,s,marks);auto head=elapsed(t);
        for(u d=0;d<4;++d){
            t=Clock::now();Packed p(x,z,d);auto lower=elapsed(t);
            t=Clock::now();p.send(out,x,z);auto write=elapsed(t);
            cout<<i<<'\t'<<b.n<<'\t'<<d<<'\t'<<z.root<<'\t'<<z.shift<<'\t'<<z.paths.size()<<'\t'<<z.starts.size()<<'\t'<<p.levels.size()<<'\t'<<p.paid<<'\t'<<p.body.size()<<'\t'<<p.head<<'\t'<<p.size<<'\t'<<p.visits<<'\t'<<p.leaf<<'\t'<<p.fills<<'\t'<<total<<'\t'<<tag<<'\t'<<late<<'\t'<<book<<'\t'<<head<<'\t'<<lower<<'\t'<<write<<'\n';
        }
        y.seekg(b.n,ios::cur);
    }
    out.flush();assert(i==431&&y.peek()==EOF&&out);
    cerr<<i<<" blocks, "<<out.tellp()<<" B exported\n";
}
