// Exact balance audit on the full point graph. Oracle arrays are not a timing arm.
#define TRACE_MASS
#include "record.hpp"
using namespace burst;
using namespace std;

struct Ledger {
    V<u> v;
    u live=0;
    explicit Ledger(u n): v(n) {}
    void add(u i,u amount) {
        if (amount && !v.at(i)) ++live;
        v.at(i)+=amount;
    }
    void sub(u i,u amount) {
        assert(amount && v.at(i)>=amount);
        v.at(i)-=amount;
        if (!v.at(i)) --live;
    }
};

void census(const Ink& a,u id,u gate) {
    const u n=a.n, tiles=(n+31)/32;
    V<u> rep(n,inf), fragment(n,inf), width(n);
    V<u> last(n,inf), last_payload(n,inf), last_fragment(n,inf);
    u nf=0, next=n;
    for (auto [dst,src,len,w] : a.writes) {
        assert(dst+len==next);
        next=dst;
        for (u j=len;j--;) {
            const u x=dst+j;
            width[x]=w;
            const bool alias=src!=inf && w<gate;
            rep[x]=alias?rep.at(src+j):x;
            if (alias) {
                if (j+1==len || x%32==31 || rep[x]+1!=rep[x+1]) ++nf;
                fragment[x]=nf-1;
            }
        }
    }
    assert(next==0);
    // Independent direct last-use census. Every edge visits a locator and its payload.
    for (u x=n;x--;) {
        const u y=a.donor[x];
        if (y==inf) continue;
        assert(y>x && y<n);
        last[y]=x;
        last_payload.at(rep[y])=x;
        if (fragment[y]!=inf) last_fragment.at(fragment[y])=x;
    }
    Ledger address(n), payload(n), direct(tiles), aliases(tiles), resident(tiles), records(nf);
    u peak=0, peak_direct=0, peak4=0, peak_payload=0, peak_alias=0, peak_records=0;
    wide A=0,B=0,phantom=0;
    for (u x=n;x--;) {
        const u y=a.donor[x], w=width[x], f=fragment[x];
        const bool flat=f!=inf;
        if (y!=inf) {
            const u r=rep[y];
            assert(rep[x]==(flat?r:x) && a.output[x]==a.output[r]);
            address.sub(y,w);
            direct.sub(y/32,w);
            if (fragment[y]!=inf) {
                aliases.sub(y/32,w);
                records.sub(fragment[y],w);
                assert((records.v[fragment[y]]==0)==(last_fragment[fragment[y]]==x));
            }
            // Remaining beneficiaries move to the alias, but not to a new payload.
            const u debit=flat?1:w;
            payload.sub(r,debit);
            resident.sub(r/32,debit);
            A-=w; B-=debit;
            assert((address.v[y]==0)==(last[y]==x));
            // On a flattened transfer more uses of the same payload can be born here.
            assert((payload.v[r]==0)==(last_payload[r]==x));
            phantom+=!address.v[y] && payload.v[r]>0;
        }
        address.add(x,w-1);
        direct.add(x/32,w-1);
        A+=w-1;
        assert((address.v[x]==0)==(last[x]==inf));
        if (flat) {
            aliases.add(x/32,w-1);
            records.add(f,w-1);
        } else {
            payload.add(x,w-1);
            resident.add(x/32,w-1);
            B+=w-1;
            assert((payload.v[x]==0)==(last_payload[x]==inf));
        }
        assert(A==B && A<=x && resident.live+aliases.live>=direct.live);
        peak_direct=max(peak_direct,36*direct.live);
        peak_payload=max(peak_payload,36*resident.live);
        peak_alias=max(peak_alias,aliases.live);
        peak_records=max(peak_records,records.live);
        peak=max(peak,36*resident.live+8*records.live);
        peak4=max(peak4,36*resident.live+4*records.live);
    }
    assert(!A && !B && !address.live && !resident.live && !records.live && !aliases.live);
    cout<<id<<'\t'<<gate<<'\t'<<n<<'\t'<<peak_direct<<'\t'<<peak_payload<<'\t'<<peak_alias
        <<'\t'<<peak_records<<'\t'<<peak<<'\t'<<peak4<<'\t'<<phantom<<'\t'<<nf<<'\n';
}

int main(int argc,char**argv) {
    assert(argc==3);
    ifstream in(argv[1],ios::binary),ref(argv[2],ios::binary);
    assert(in && ref);
    Input s;
    u id=0;
    wide total=0;
    cout<<"block\tgate\tn\tdirect\tpayload\talias_tiles\trecords\tjoint\tjoint4\tdivergent\tfragments\n";
    while(s.read(in,ref)) {
        Ink a;
        a.setup<false>(s,0);
        a.producer.assign(s.n,inf);
        a.donor.assign(s.n,inf);
        a.write<true>();
        assert(!a.end && a.output==s.truth);
        for(u g : {1u,8u,16u,inf}) census(a,id,g);
        id++;
        total+=s.n;
    }
    assert(id==431 && total==209706557);
}
