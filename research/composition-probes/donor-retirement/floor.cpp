// Offline lower bounds over every cut. Use actual direct reads, not width debits.
#define TRACE_MASS
#include "record.hpp"
#include <set>
using namespace burst;
using namespace std;

struct Tile {
    u fresh=0, copies=0;
    u mandatory() const { return fresh?36:0; }
    u floor() const { return fresh?36:min(36u,8*copies); }
    u direct() const { return fresh||copies?36:0; }
};

void audit(const Ink& a,u id) {
    const u n=a.n;
    V<u> root(n,inf), piece(n,inf), reads(n), active(n), lineage(n);
    V<Tile> tiles((n+31)/32);
    u np=0, next=n;
    for (auto [dst,src,len,w]: a.writes) {
        assert(dst+len==next && w);
        next=dst;
        for (u j=len;j--;) {
            const u x=dst+j, y=a.donor.at(x);
            if (y==inf) {
                assert(src==inf);
                root[x]=x;
            } else {
                assert(src+j==y && y>x && root.at(y)<n);
                root[x]=root[y];
                ++reads[y];
                if (j+1==len || x%32==31) ++np;
                piece[x]=np-1;
            }
        }
    }
    assert(next==0);
    u fresh=0, lower=0, direct=0, roots=0, live=0;
    u mf=0, ml=0, md=0, mr=0, mp=0, at=inf;
    auto adjust=[&](u x,bool add) {
        auto& tile=tiles.at(x/32);
        fresh-=tile.mandatory(); lower-=tile.floor(); direct-=tile.direct();
        auto& k=lineage.at(root[x]);
        if (add) {
            if (!k++) ++roots;
            ++live;
            if (piece[x]==inf) ++tile.fresh;
            else if (!active.at(piece[x])++) ++tile.copies;
        } else {
            assert(k && live);
            if (!--k) --roots;
            --live;
            if (piece[x]==inf) {
                assert(tile.fresh);
                --tile.fresh;
            } else {
                auto& cnt=active.at(piece[x]);
                assert(cnt && tile.copies);
                if (!--cnt) --tile.copies;
            }
        }
        fresh+=tile.mandatory(); lower+=tile.floor(); direct+=tile.direct();
    };
    for (u x=n;x--;) {
        const u y=a.donor[x];
        if (y!=inf) {
            assert(reads[y]);
            if (!--reads[y]) adjust(y,false);
        }
        if (reads[x]) adjust(x,true);
        assert(fresh<=lower && lower<=direct && roots<=live && live*36<=direct*32);
        mf=max(mf,fresh);
        if (ml<lower) { ml=lower; at=x; }
        md=max(md,direct); mr=max(mr,roots); mp=max(mp,live);
    }
    assert(!direct && !fresh && !lower && !roots && !live);
    // Rebuild the witness cut from scratch. No incremental state or piece IDs.
    if (ml) {
        V<bool> demanded(n,false);
        for (u i=0;i<at;i++) {
            const u y=a.donor[i];
            if (y!=inf && y>=at) demanded[y]=true;
        }
        V<bool> first(tiles.size(),false);
        V<set<u>> seen(tiles.size());
        for (auto [dst,src,len,w]: a.writes) {
            for (u i=dst;i<dst+len;i++) if (demanded[i]) {
                if (src==inf) first[i/32]=true;
                else seen[i/32].insert(dst);
            }
        }
        u check=0, must=0, hist[6]={};
        for (u i=0;i<tiles.size();i++) {
            if (first[i]) ++must;
            else ++hist[min(5u,u(seen[i].size()))];
        }
        check=36*(must+hist[5]);
        for (u k=1;k<5;k++) check+=8*k*hist[k];
        assert(check==ml);
        if (id==270) {
            cerr<<"block "<<id<<" after "<<at<<" floor "<<check<<" mandatory "<<must;
            for (u k=0;k<=5;k++) cerr<<" k"<<k<<"="<<hist[k];
            cerr<<'\n';
        }
    }
    cout<<id<<'\t'<<n<<'\t'<<md<<'\t'<<mf<<'\t'<<ml<<'\t'<<at<<'\t'<<mr<<'\t'<<mp<<'\n';
}

int main(int argc,char**argv) {
    assert(argc==3);
    ifstream in(argv[1],ios::binary),ref(argv[2],ios::binary);
    assert(in && ref);
    Input s;
    u id=0;
    wide total=0;
    cout<<"block\tn\tdirect\tfresh\tfloor\tcut\tlineages\tpoints\n";
    while(s.read(in,ref)) {
        Ink a;
        a.setup<false>(s,0);
        a.producer.assign(s.n,inf);
        a.donor.assign(s.n,inf);
        a.write<true>();
        assert(!a.end && a.output==s.truth);
        audit(a,id++);
        total+=s.n;
    }
    assert(id==431 && total==209706557);
}
