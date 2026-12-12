#include "local_program.hpp"
#include <chrono>
#include <fstream>
using namespace std;
using namespace chains;
using Clock=chrono::steady_clock;
u read32(istream&f){u a;f.read((char*)&a,4);assert(f);return a;}
void put(ostream&f,u v){f.write((char*)&v,4);}
template<class T>void vector_out(ostream&f,const V<T>&v){
    put(f,v.size());if(v.size())f.write((const char*)v.data(),v.size()*sizeof(T));
}
void save(ostream&f,const Program&s){
    static_assert(sizeof(Index)==8);
    put(f,s.b.n);put(f,s.root);put(f,s.split);
    vector_out(f,s.pool);vector_out(f,s.unit);vector_out(f,s.use);
    vector_out(f,s.starts);vector_out(f,s.alarms);vector_out(f,s.rows);
}
uint64_t elapsed(Clock::time_point t){
    return chrono::duration_cast<chrono::nanoseconds>(Clock::now()-t).count();
}
int main(int argc,char**argv){
    assert(argc==4);
    ifstream in(argv[1],ios::binary),marks(argv[2],ios::binary);
    ofstream out(argv[3],ios::binary);assert(in&&marks&&out);
    u block=0;
    cout<<"block\tk\tn\tslots\tpackets\talarms\tpool\tunits\tcommands\tlabels\thot\tliteral\tbase_B\tdirect\tindirect\tscan_ns\tu_ns\tproject_ns\tbook_ns\tcompile_ns\twrite_ns\n";
    while(in.peek()!=EOF){
        ++block;u r=read32(in);V<u> input(r);
        in.read((char*)input.data(),4*r);assert(in);
        u mark=read32(marks);
        auto t=Clock::now();
        Builder b(input);auto setup=elapsed(t);
        t=Clock::now();auto ticks=TripleCover(b.l).starts(b.l);auto scan=elapsed(t);
        for(u k:{0,8}){
            t=Clock::now();
            while(b.k<k)b.advance();
            auto ns=setup+elapsed(t);
            t=Clock::now();Marks h(b,ticks);auto project=elapsed(t);
            t=Clock::now();Book x(b,mark,4,&h.pin);auto book=elapsed(t);
            t=Clock::now();Program s(x,{k==0?16u:4u,0,4},h.pin);auto compile=elapsed(t);
            t=Clock::now();save(out,s);auto write=elapsed(t);
            s.check();
            uint64_t base=36+s.pool.size()+4*(s.starts.size()+s.alarms.size())+8*s.rows.size();
            cout<<block<<'\t'<<k<<'\t'<<x.n<<'\t'<<s.rows.size()<<'\t'<<x.graph.a.size()<<'\t'<<s.alarms.size()<<'\t'<<s.pool.size()<<'\t'<<s.unit.size()<<'\t'<<s.use.size()<<'\t'<<s.shared<<'\t'<<s.hot_bytes<<'\t'<<s.literal_bytes<<'\t'<<base<<'\t'<<base+4*s.use.size()<<'\t'<<base+4*s.unit.size()+(s.unit.size()>65536?4:2)*s.use.size()<<'\t'<<scan<<'\t'<<ns<<'\t'<<project<<'\t'<<book<<'\t'<<compile<<'\t'<<write<<'\n';
        }
        marks.seekg(b.n,ios::cur);
    }
    assert(block==431&&marks.peek()==EOF);out.flush();assert(out);
    cerr<<block<<" blocks with parity by program, "<<out.tellp()<<" B exported\n";
}
