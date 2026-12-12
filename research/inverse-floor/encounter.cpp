// Reuse the archived signed-queue constructor. Export its binary grammar,
// not the answer order or any spelling. Local, checked Wikidata fixtures.
#include "sew/loose.hpp"
using namespace sew;
static uint32_t word(std::istream& f){
   uint32_t x=0;
   f.read((char*)&x,4);
   assert(f.good());
   return x;
}
static void put(std::ostream& f,uint32_t x){f.write((const char*)&x,4);}
int main(int argc,char**argv){
    assert(argc==4);
    std::ifstream in(argv[1],std::ios::binary),reference(argv[2],std::ios::binary);
    std::ofstream out(argv[3],std::ios::binary);
    assert(in&&reference&&out);
    uint64_t n=0,h=0,t=0,total=0,big=0;
    int blocks=0;
    while (in.peek()!=EOF){
        Tape v;
        v.crc=word(in);v.p=word(in);int e=word(in),count=word(in);
        assert(e>=2&&e<=257&&count>=1&&count<=900001);
        v.alphabet.resize(256);in.read((char*)v.alphabet.data(),256);
        v.alphabet.resize(e-1);
        vector<uint16_t> buf(count);
        in.read((char*)buf.data(),count*2);
        assert(in&&buf.back()==e);
        v.a.assign(buf.begin(),buf.end());
        Raw r(v);
        Loose s(v.p,Scan<false>::acquire(r,v.alphabet),false);
        bool valid=s.run(r,v.alphabet);
        assert(valid);
        auto raw=s.emit();
        assert(raw&&s.b.alt==0&&s.b.pending==0&&crc(*raw)==v.crc);
        Bytes check(raw->size());
        reference.read((char*)check.data(),check.size());
        assert(reference&&check==*raw);
        n+=r.n;total+=raw->size();
        h+=s.hubs.size();t+=s.terms.size()-1;
        if(r.n>500000)big+=s.hubs.size();
        put(out,v.crc);put(out,r.n);put(out,s.root);put(out,s.hubs.size());put(out,s.terms.size());
        for(auto u:s.hubs){put(out,u.pre);put(out,u.body);put(out,u.post);put(out,u.to);}
        for(auto q:s.terms){put(out,q.x);put(out,q.y);put(out,q.n);put(out,q.c);}
#ifdef RANK_AUDIT
        assert(s.rows.size()==s.hubs.size()&&s.widths.size()==s.terms.size());
        for(auto [pos,idx]:s.rows){put(out,pos);put(out,idx);}
        for(auto value:s.widths)put(out,value);
#endif
        blocks++;
    }
    out.close();
    assert(out.good()&&in.eof()&&reference.peek()==EOF&&blocks==431);
    std::cout<<"blocks n hubs large_hubs terms decoded "<<blocks<<" "<<n<<" "<<h<<" "<<big<<" "<<t<<" "<<total<<'\n';
}
