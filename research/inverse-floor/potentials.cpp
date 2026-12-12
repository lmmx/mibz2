#include "reset.hpp"
#include <fstream>
#include <tuple>
#include <chrono>
using namespace reset;
using namespace std;
uint64_t checks=0,supported_checks=0,all_cuts=0,assignments=0;
u read32(istream &f){u w;f.read((char*)&w,4);assert(f.good());return w;}
void check_reset(){
    for(u n=2;n<=12;++n)for(u mask=0;mask<(1u<<n);++mask){
        Bytes w;
        for(u j=0;j<n;j++)w.push_back((mask>>j)&1);
        for(u d=2;d<n;d++){
            if(w[d-1]==w[d])continue;
            u k=d-1;while(k&&w[k-1]==w[d-1])--k;
            if(!k||d-k>3)continue;
            for(u letter=0;letter<=2;letter++)for(u cnt=0;cnt<=4;cnt++){
                Bytes test(cnt,letter);test.insert(test.end(),w.begin(),w.end());
                Bytes a,b;
                bool ref=expand(test,a);
                assert(expand(Read(test).first(cnt+d),b));
                bool split=expand(Read(test).subspan(cnt+d),b);
                assert(ref==split&&a==b);++all_cuts;
            }
        }
    }
}
pair<ll,ll> brute(const Options&t){
    ll ra=Flow::inf,de=ra;
    V<u>w(t.list.size());
    while(true){
        assignments++;
        if(t.feasible(w)){
            ll raw=0,decoded=0;
            for(u i=0;i<t.r.dest.size();++i){
                auto word=t.spelling(i,w);Bytes out;
                assert(expand(word,out));
                raw+=word.size();decoded+=out.size();
            }
            ra=min(ra,raw);de=min(de,decoded);
        }
        u i=0;
        while(i<w.size()&&++w[i]==t.list[i].d.size()){w[i]=0;++i;}
        if(i==w.size())break;
    }
    return {ra,de};
}
struct Size {
    ll raw=0,decoded=0,weighted=0,weight_decoded=0;
    u uses=0,codes=0,runs=0,multi=0,chunk=0,chunk_decoded=0,max_size=0;
    u seam=0,split=0,primary_ring=0;
};
struct Material {
    V<Read> raw;
    V<Bytes> decoded;
    V<u> lengths;
    Size s;
    explicit Material(const Options&t,const V<u>&w,const Material*initial){
        for(u j=0;j<t.r.dest.size();++j){
            auto word=t.spelling(j,w);
            auto&e=t.b.g.arc[j];u x=e.source,y=t.r.dest[j];
            raw.push_back(word);decoded.emplace_back();
            auto&out=decoded.back();assert(expand(word,out));
            u dn=out.size();
            lengths.push_back(dn);
            s.decoded+=dn;s.raw+=word.size();
            s.weighted+=ll(e.width)*word.size();s.weight_decoded+=ll(e.width)*dn;
            s.max_size=max(s.max_size,dn);
            if(word.size()){
                s.uses+=e.width;s.codes++;
                s.chunk+=e.width*((word.size()+31)/32);s.chunk_decoded+=e.width*((dn+31)/32);
                if(word.size()>32)s.multi+=e.width;
            }
            if(word.size()!=dn||!equal(word.begin(),word.end(),out.begin()))++s.runs;
            if(initial){
                ll delta=ll(t.list[x].p[w[x]])-t.list[y].p[w[y]];
                assert(dn==initial->lengths[j]+delta);
            }
        }
        assert(s.weighted==ll(t.b.stats.back().weighted));
        if(initial)assert(s.weight_decoded==initial->s.weight_decoded);
    }
    void audit(const Options&t,const V<u>&w,u mark,const Bytes&truth){
        auto&b=t.b;
        Position pos{mark,0};
        for(u k=0;k<b.k;++k)pos=b.move_mark(k,pos);
        Bytes expected;
        bool ok=expand(truth,expected);
        V<u> ids;
        u shift=0;
        for(u j=0;j<b.g.node.size();++j){
            auto&v=b.g.node[j];
            if(pos.row<v.lo||pos.row>=v.hi)continue;
            u at=v.base+pos.row-v.lo,root=at;
            do{
                auto q=t.r.table[at];
                ids.push_back(q.label);
                at=q.next;
                assert(ids.size()<=b.g.mass);
            }while(at!=root);
            shift=t.list[j].d[w[j]];
            break;
        }
        checks++;
        if(ids.empty()){
            s.primary_ring++;
            Ready rd(b);assert(rd.decode(b,mark)==truth);
            return;
        }
        supported_checks++;
        reverse(ids.begin(),ids.end());
        V<u> start;
        Bytes sample;
        for(u i:ids)if(raw[i].size()){
            start.push_back(sample.size());sample.insert(sample.end(),raw[i].begin(),raw[i].end());
        }
        assert(sample.size()>0&&sample.size()<=b.n);
        u period=sample.size();
        u from=(pos.shift%period+2*period-b.n%period-shift%period)%period;
        u cursor=from;
        for(auto a:truth){assert(a==sample[cursor]);if(++cursor==period)cursor=0;}
        V<u> kept;
        for(auto i:ids)if(raw[i].size())kept.push_back(i);
        assert(kept.size()==start.size());
        u j=upper_bound(start.begin(),start.end(),from)-start.begin()-1;
        u residue=from-start[j],left=b.n;
        bool success=true;
        Bytes actual;
        while(left){
            u id=kept[j];
            Read whole=raw[id];
            u grab=min(left,u(whole.size())-residue);
            assert(grab);
            if(grab==whole.size()){
                auto&v=decoded[id];
                actual.insert(actual.end(),v.begin(),v.end());
            }else{
                s.seam+=grab;s.split++;
                if(!expand(whole.subspan(residue,grab),actual)){
                    assert(grab==left);success=false;
                }
            }
            residue=0;left-=grab;
            if(++j==kept.size())j=0;
        }
        assert(actual==expected&&success==ok);
    }
};
void census(const Builder&b,u block,u mark,const Bytes&truth,const Truth* small){
    Route route(b);Options t(b,route);
    pair<ll,ll> limit{};
    if(small&&!t.missing)limit=brute(t);
    V<Material> ref;
    u extra=b.n-b.stats.back().weighted;
    for(u r=0;r<=min_decoded;r++){
        Rule rule=Rule(r);
        Size s;
        auto start=chrono::steady_clock::now();
        bool valid=t.supported(rule);
        auto pick=valid?t.pick(rule):V<u>{};
        auto ns=chrono::duration_cast<chrono::nanoseconds>(chrono::steady_clock::now()-start).count();
        if(valid){
            assert(t.feasible(pick));
            Material m(t,pick,ref.empty()?nullptr:&ref[0]);
            if(small){
                assert(m.s.raw>=limit.first&&m.s.decoded>=limit.second);
                if(rule==min_raw)assert(m.s.raw==limit.first);
                if(rule==min_decoded)assert(m.s.decoded==limit.second);
                for(u j=0;j<b.n;j++)m.audit(t,pick,j,small->answer(j));
            }else m.audit(t,pick,mark,truth);
            s=m.s;
            if(rule==first)ref.push_back(move(m));
        }else if(small){
            Ready cover(b);
            for(u i=0;i<b.n;i++){
                assert(cover.decode(b,i)==small->answer(i));checks++;
            }
        }else{
            Ready cover(b);assert(cover.decode(b,mark)==truth);
        }
        if(block) cout<<block<<'\t'<<b.k<<'\t'<<r<<'\t'<<b.n<<'\t'<<b.g.mass<<'\t'<<b.g.node.size()<<'\t'<<b.g.arc.size()<<'\t'<<extra<<'\t'<<t.missing<<'\t'<<t.mass<<'\t'<<t.unhit<<'\t'<<valid<<'\t'<<s.raw<<'\t'<<s.decoded<<'\t'<<s.weighted<<'\t'<<s.weight_decoded<<'\t'<<s.uses<<'\t'<<s.codes<<'\t'<<s.runs<<'\t'<<s.multi<<'\t'<<s.chunk<<'\t'<<s.chunk_decoded<<'\t'<<s.max_size<<'\t'<<s.seam<<'\t'<<s.split<<'\t'<<s.primary_ring<<'\t'<<ns<<'\n';
    }
}
void tiny(){
    for(u n=1;n<=10;n++)for(u i=0;i<(1u<<n);i++){
        V<u> input;
        for(u j=0;j<n;j++){
            byte_t a=(i>>j)&1;
            if(!input.empty()&&byte_t(input.back())==a)input.back()+=256;
            else input.push_back(256+a);
        }
        Truth ref(input,false);
        Builder b(input);
        for(u depth:{4,6,10}){
            while(b.k<depth)b.advance();
            census(b,0,0,{},&ref);
        }
    }
}
int main(int argc,char**argv){
    check_reset();tiny();
    cerr<<all_cuts<<" reset tests, "<<assignments<<" brute assignments, "<<checks<<" marked checks including "<<supported_checks<<" retimed active\n";
    if(argc==1)return 0;
    assert(argc==3||argc==4);
    ifstream in(argv[1],ios::binary),raw(argv[2],ios::binary);assert(in&&raw);
    cout<<"block\tk\trule\tn\tm\tvertices\tarcs\textra\tmissing\tmass\tunhit\tvalid\traw\tdecoded\tweighted\tweighted_dec\tuses\tcodes\truns\tmulti\tchunk\tchunk_dec\tmax\tseam\tsplit\tring\tchoose_ns\n";
    u block=0;
    while(in.peek()!=EOF){
        ++block;u r=read32(in);
        V<u> input(r);
        in.read((char*)input.data(),4*r);assert(in.good());
        u mark=read32(raw);
        Builder b(input);
        Bytes ref(b.n);
        raw.read((char*)ref.data(),b.n);assert(raw.good());
        for(u k:{16,18,24,28,32}){
            while(b.k<k)b.advance();
            census(b,block,mark,ref,nullptr);
        }
        if(argc==4&&block==u(atoi(argv[3])))break;
    }
    if(argc==3)assert(block==431&&raw.peek()==EOF);
    cerr<<block<<" corpus blocks checked\n";
}
