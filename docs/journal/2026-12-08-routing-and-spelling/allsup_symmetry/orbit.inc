// Independent row-wise census. Reuse the fields.cpp phase and permutation
// witness, but count the failed pairs by testing every two-point orbit.
// This is an oracle only. It is never linked into the price experiment.
int main(int argc,char**argv) {
    check(argc==3);
    ifstream f(argv[1],ios::binary);
    check(bool(f));
    string l(istreambuf_iterator<char>(f),{});
    int root=stoi(argv[2]);
    Column c(l);
    auto q=c.initial;
    for(int depth=1;depth<=7;++depth) {
        auto e=overlay(q);
        if(depth<=3 || depth==7) {
            int chords=0,active=0;
            auto h=phases(q,e,"wide",chords,active);
            V t(c.n),s(c.n);
            iota(t.begin(),t.end(),0);
            for(int i=0;i<int(q.size());++i) {
                auto [lo,y,w]=q[i];
                for(int j=lo+((lo^h[i])&1);j+1<lo+w;j+=2) swap(t[j],t[j+1]);
            }
            for(int i=0;i<c.n;++i) s[c.p[i]]=c.p[t[i]];
            V H=repair(s,t);
            V cut(c.n),bad(c.n);
            int interrupted=0,lonely=0,changed=0;
            for(int i=0;i<c.n;++i) {
                int y=c.p[i];
                check(H[c.p[t[i]]]==t[H[y]]);
                cut[i]=H[y]!=y;
                bad[i]=c.p[t[i]]!=t[y];
                if(i<t[i]) interrupted+=bad[i];
                if(i==t[i]) lonely+=bad[i];
                changed+=cut[i];
            }
            for(int i=0;i<c.n;++i) check(bad[i]==int(cut[i]||cut[t[i]]));
            int singleton=(root==t[root]);
            int extra_pair=(!singleton && !bad[root]);
            int extra_mark=!cut[root];
            cut[root]=1;
            int visits=0,points=0,j=root;
            // Traverse true first returns on the marked cycle without ever
            // assuming that the commuting witness has the correct orbit.
            do {
                ++visits;
                do {
                    check(++points<=c.n);
                    j=c.p[j];
                } while(!cut[j]);
            } while(j!=root);
            check(points==c.n && visits==changed+extra_mark);
            cout<<depth<<','<<interrupted<<','<<lonely<<','<<extra_pair<<','
                <<singleton<<','<<extra_mark<<','<<visits<<'\n';
        }
        if(depth!=7) q=refine(e);
    }
}
