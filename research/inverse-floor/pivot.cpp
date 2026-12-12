#include "switches.hpp"
#include <sstream>
using namespace switches;
using Choices=std::array<Tape,431>;
void load(Choices&cases,const char*path,bool extra){
    std::ifstream f(path);assert(f);
    std::string line;std::getline(f,line);
    while(std::getline(f,line)){
        std::istringstream in(line);u id;in>>id;wide k=0;
        for(u i=0;i<(extra?11u:14u);i++){in>>k;assert(in);}
        assert(cases[id].empty()&&k<=42);
        for(u j=0;j<k;j++){
            char separator=0;
            if(j){in>>separator;assert(separator==',');}
            u at;in>>at;assert(in&&at<96&&(!j||cases[id].back()<at));cases[id].push_back(at);
        }
    }
}
void encode(const Bytes&v,u i,u stop,Bytes&raw){
    raw.clear();
    while(i<stop){
        u j=i+1;
        while(j<stop&&v[j]==v[i]&&j-i<255)j++;
        u k=j-i;
        raw.insert(raw.end(),std::min(4u,k),v[i]);
        if(k>=4)raw.push_back(b(k-4));
        i=j;
    }
}
int main(int argc,char**argv){
    assert(argc==6);Choices cases;load(cases,argv[2],false);load(cases,argv[3],true);
    std::ofstream graph(argv[5]);assert(graph);graph<<"block\tsuccessors\n";
    Bytes out,recoded;
    std::cout<<"block\tbytes\tn\tbits\tflips\tchanged_bits\tfirstbit\tlastbit\taltered\tfirstout\tfixed\tresize\tcodes\tlines\tmoved\tmisaligned\tbad_local\tequal_join\tactions\tselections\n";
    Hidden h,j;Render r;
    each(argv[1],[&](u id,const Block&z,const Lap&l,const Bytes&source){
        if(!id)out=source;
        auto side=h.project(z,z.symbol,96,false);
        Tape old,fresh;
        // Give the renderer the projection alone. It reconstructs the
        // location of every open port before the witness is consulted.
        assert(j.project(z,h.known,96,false)==Bytes(side.size(),0));
        assert(j.known==h.known&&j.pairs==h.pairs);
        r.make(z.used,z.p,j.known,j.pairs);
        r.take(side,l.decoded,z.crc,old);
        assert((z.n>450000)==(!cases[id].empty()));
        if(cases[id].empty())return;
        assert(side.size()==96);
        u bad=0,equal=0;
        graph<<id<<'\t';
        for(u slot=0;slot<r.root.size();slot++){
            auto&s=r.slices[r.root[slot]];
            graph<<(slot?",":"")<<s.next;
            assert(s.start<s.stop);
            encode(r.loan,s.start,s.stop,recoded);
            auto a=l.when[s.x];assert(a+s.s.raw<=z.n);
            if(recoded.size()!=s.s.raw||!std::equal(recoded.begin(),recoded.end(),l.raw.begin()+a))bad++;
            if(s.next){
                u k=s.next;
                auto f=[&](u at){return r.loan[r.slices[r.root[at]].start];};
                assert(f(k)==f(((k-1)^1)+1));
                equal+=r.loan[s.stop-1]==f(k);
            }
        }
        graph<<'\n';
        for(u i:cases[id])side[i]^=1;
        Tape v=h.reconstruct(side);z.encode(out,v);
        Cursor c{out,z.start};assert(c.marker());Block q;q.parse(c);
        assert(q.start==z.start&&q.beg==z.beg&&q.end==z.end&&q.crc==z.crc&&q.p==z.p);
        assert(q.bits==z.bits&&q.symbol==v&&q.n==z.n&&q.which==z.which&&q.used==z.used);
        assert(j.project(q,v,96,false)==side&&j.known==h.known&&j.pairs==h.pairs);
        Lap other;other.trace(q);r.take(side,other.decoded,q.crc,fresh);
        u first=inf,last=0,change=0,lines=0,line=inf,codes=0,chars=0,moved=0,misaligned=0,y=inf;
        assert(l.decoded.size()==other.decoded.size());
        for(u i=0;i<z.symbol.size();i++)codes+=z.symbol[i]!=v[i];
        for(u i=z.beg;i<z.end;i++)if((source[i>>3]^out[i>>3])>>(7-i%8)&1){
            first=std::min(first,i-z.beg);last=i-z.beg;change++;
            if(i/512!=line){line=i/512;lines++;}
        }
        for(u i=0;i<l.decoded.size();i++)if(l.decoded[i]!=other.decoded[i]){
            chars++;y=std::min(y,i);
        }
        for(u i=0;i<old.size();i++){
            auto&s=r.slices[i];assert(l.before[s.x]==old[i]&&other.before[s.x]==fresh[i]);
            if(fresh[i]!=old[i])moved+=s.s.count;
            if((fresh[i]-old[i])&7)misaligned+=s.s.count;
        }
        assert(change&&chars&&moved&&chars<=moved);
        std::cout<<id;
        for(auto x:{u(l.decoded.size()),z.n,z.end-z.beg,u(cases[id].size()),change,first,last,chars,y,
                    1u,0u,codes,lines,moved,misaligned,bad,equal,u(side.size())})std::cout<<'\t'<<x;
        std::cout<<'\t';
        for(u i=0;i<cases[id].size();i++)std::cout<<(i?",":"")<<cases[id][i];
        std::cout<<'\n';
    });
    std::ofstream f(argv[4],std::ios::binary);f.write((const char*)out.data(),out.size());assert(f);
}
