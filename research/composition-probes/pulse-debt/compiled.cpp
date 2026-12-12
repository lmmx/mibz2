// Trusted full-lap experimental input only. Build the entire message, then discard the graph.
#include "calls/forward.hpp"
using namespace calls;

static void put(Bytes& out, unsigned x, int n) {
    while (n--) {
        out.push_back(Byte(x));
        x >>= 8;
    }
    assert(!x);
}

static unsigned get(const Bytes& p, size_t& pos, int n) {
    unsigned x = 0;
    for (int i=0; i<n; ++i) x |= unsigned(p.at(pos++)) << (8*i);
    return x;
}

// 0..175 literal, 176 escape, 177 end of head, 178..255 high part of call.
static Bytes compile(const Column& c) {
    Order d;
    d.load(c);
    Builder g(d);
    g.build();
    assert(g.heads.back()==g.mark && g.heads.size()<=78*256);
    vector<int> id(g.g.size(),-1);
    for(size_t i=0;i<g.heads.size();++i) id[g.heads[i]]=int(i);
    Bytes message, code;
    put(message,c.n,3);
    put(message,g.heads.size(),2);
    put(message,c.crc,4);
    int letters=0, calls_made=0;
    for(int head:g.heads){
        put(message,code.size(),3);
        for(int j=head;j>=0;j=g.g[j].next){
            ++letters;
            int ch=d.e[j].word-1;
            assert(0<=ch && ch<256);
            if(ch>=176) code.push_back(176);
            code.push_back(ch);
            const auto& a=g.g[j];
            for(int u=0;u<a.count;++u){
                int v=id.at(g.children.at(a.begin+u).id);
                assert(0<=v && v<id[head]);
                code.push_back(178+(v>>8));
                code.push_back(v&255);
                ++calls_made;
            }
        }
        code.push_back(177);
    }
    assert(size_t(letters)==d.e.size() && size_t(calls_made)==g.children.size());
    message.insert(message.end(),code.begin(),code.end());
    std::cout<<letters<<','<<calls_made<<','<<g.heads.size()<<','<<message.size()<<',';
    return message;
}

struct Memo { int start=-1, len=0; };
static_assert(sizeof(Memo)==8);
struct Writer {
    const Bytes& p;
    Bytes raw;
    vector<Memo> memo;
    int end, opens=0, copies=0;
    unsigned checksum;
    explicit Writer(const Bytes& program):p(program){
        size_t pos=0;
        end=get(p,pos,3);
        raw.resize(end);
        memo.resize(get(p,pos,2));
        checksum=get(p,pos,4);
        emit(int(memo.size())-1);
        assert(!end && size_t(opens)==memo.size());
    }
    void emit(int id){
        Memo& m=memo.at(id);
        if(m.start>=0){
            ++copies;
            assert(end>=m.len && m.start>=end && m.start+m.len<=int(raw.size()));
            end-=m.len;
            std::copy_n(raw.begin()+m.start,m.len,raw.begin()+end);
            return;
        }
        ++opens;
        int top=end;
        size_t off=9+3*id;
        size_t pos=9+3*memo.size()+get(p,off,3);
        for(;;){
            int x=p.at(pos++);
            if(x==177) break;
            if(x>=178){
                int child=(x-178)*256+p.at(pos++);
                assert(child<id);
                emit(child);
            } else {
                assert(end>0);
                raw[--end]=x==176?p.at(pos++):x;
            }
        }
        m={end,top-end};
    }
};

int main(int argc,char**argv){
    assert(argc==2);
    std::cout<<"block,letters,calls,heads,program,copies,raw,bytes,crc\n";
    for(int i=0;i<431;++i){
        std::string name=stem(argv[1],i);
        std::cout<<i<<',';
        Bytes message=compile(diag::read(name));
        Writer w(message);
        Column c=diag::read(name);
        diag::Dense dense(c);
        assert(dense.period==c.n && int(w.raw.size())==c.n);
        Bytes output;
        int run=0,last=-1,j=c.primary;
        for(Byte a:w.raw){
            assert(a==dense.f[j]);
            j=dense.psi[j];
            if(run==4){
                output.insert(output.end(),a,Byte(last));
                run=0;
            } else {
                run=(run && a==last)?run+1:1;
                last=a;
                output.push_back(a);
            }
        }
        auto ref=diag::file(name+".block");
        assert(run!=4 && diag::crc(output)==w.checksum && w.checksum==c.crc);
        assert(output.size()+4==ref.size() && std::equal(output.begin(),output.end(),ref.begin()+4));
        std::cout<<w.copies<<','<<w.raw.size()<<','<<output.size()<<','<<w.checksum<<'\n';
    }
}
