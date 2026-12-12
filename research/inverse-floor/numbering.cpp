#include "signature.hpp"
using namespace signature;
wide numbered(u method,const signature::Field&f){
    wide mask=(1ULL<<f.bits)-1,v=f.key;
    switch(method){
        case 0:return v;
        case 1:return f.limit-1-v;
        case 2:return v^mask;
        case 3:return v^(v>>1);
        case 4:return ((v<<1)|(v>>(f.bits-1)))&mask;
        default:std::abort();
    }
}
int main(int argc,char**argv){
    assert(argc==2);std::ifstream in(argv[1],std::ios::binary);
    Delivery d;Square s;
    std::cout<<"i\tmethod\tcount\tsolutions\tfirst\n";
    for(u i=0;i<431;i++){
        d.load(in,i);s.init(d,2);
        if(s.unknown.empty())continue;
        auto fields=s.fields;
        for(u method=0;method<=4;method++){
            for(u j=0;j<s.fields.size();j++){
                wide v=numbered(method,fields[j]);
                s.fields[j].key=v&((1ULL<<fields[j].bits)-1);
                s.put(j,v);
            }
            for(auto j:s.stack)s.assign(j,s.id);
            wide yes=0,first=s.size;
            for(wide a=0;a<s.size;a++)if(s.trial(a)){yes++;first=std::min(first,a);}
            std::cout<<i<<'\t'<<method<<'\t'<<s.size<<'\t'<<yes<<'\t'<<first<<'\n';
        }
        if(i!=376)continue;
        auto field=s.open[0];
        auto&f=s.fields[field];
        auto&line=d.s[f.line];reorder::Hidden h;h.unpack(line.header(),line);
        assert(f.bits==30&&h.t==2&&h.k==16&&h.len[0]==3&&h.len[1]==3);
        assert(f.pieces.size()==2&&h.offset[1]==7);
        assert(s.unknown.size()==1&&s.unknown[0].a==s.unknown[0].b);
        auto group=s.deferred[0];
        auto&g=s.groups[group];
        assert(g.width==7&&g.start==16*f.line);
        for(u x=g.start;x<g.start+g.width;x++)assert(s.to[x]/16!=f.line||s.to[x]<g.start+7);
        // This self group compares its own slots against immediately
        // adjacent lines. Moving all seven together doesn't affect
        // these comparisons. Their digit becomes the second one.
        auto code=(wide(h.literal[0])<<6)|(h.literal[1]>>18);
        std::cerr<<"spells "<<h.literal[0]<<" "<<h.literal[1]<<" sorted "
                 <<fields[field].key<<" swapped "<<code<<"\n";
        for(wide v=code;v<f.limit;v+=1ULL<<30){
            g.digit=v/fact(9);
            wide yes=0;
            std::cerr<<"key "<<v<<" digit "<<g.digit<<" map";
            for(wide a=0;a<s.size;a++){yes+=s.trial(a);std::cerr<<" "<<s.signature();}
            std::cerr<<" solutions "<<yes<<"\n";
        }
    }
}
