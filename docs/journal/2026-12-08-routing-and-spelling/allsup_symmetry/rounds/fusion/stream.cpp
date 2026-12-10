// Two passes over cap-127 records. No F-indexed Strip array or image_order
// in the producer. The callback and following code are an independent audit.
#define main unused_weave_main
#include "../../pair_transport/followup/weave.cpp"
#undef main
#include <cstdint>

template<class Consumer>
int stream(const vector<uint16_t>& rec,bool repack,Consumer accept) {
    vector<uint8_t> names;
    array<vector<uint8_t>,256> fifo;
    array<int,257> row{},site{};
    // Adjacent-record lookahead is available at records_injective.
    for(size_t i=0;i<rec.size();++i) {
        int c=rec[i]>>8,w=rec[i]&255;
        bool more=i+1<rec.size() && (rec[i+1]>>8)==c;
        check(w>0 && w<=127 && (!more || w==127));
        if(repack) names.push_back(c);
        fifo[c].push_back(w+128*more);
        row[c+1]+=w;
        site[c+1]+=!more;
    }
    partial_sum(row.begin(),row.end(),row.begin());
    partial_sum(site.begin(),site.end(),site.begin());

    // Target strips in F order. Pop exactly once per capped width.
    int symbol=0,v=-1,width=0,left=0,y=0;
    size_t at=0;
    array<size_t,256> src{};
    size_t end=repack?names.size():rec.size();
    for(size_t i=0;i<end;) {
        int c,n=0;
        if(repack) {
            c=names[i];
            int tag;
            do {
                tag=fifo[c].at(src[c]++);
                n+=tag&127;
                ++i; // continuation names are redundant
            } while(tag&128);
        } else {
            c=rec[i]>>8;
            do { n+=rec[i++]&255; } while(i<end && (rec[i]>>8)==c);
        }
        int x=row[c],u=site[c]++;
        row[c]+=n;
        while(n) {
            if(!left) {
                while(symbol<256 && at==fifo[symbol].size()) {++symbol;at=0;}
                check(symbol<256);
                int tag;
                do {
                    tag=fifo[symbol].at(at++);
                    left+=tag&127;
                } while(tag&128);
                ++v;width=left;
            }
            int take=min(n,left);
            accept(Arc{u,v,x,y,take},c,symbol,width);
            left-=take;n-=take;x+=take;y+=take;
        }
    }
    check(!left && v+1==site.back() && y==row.back());
    return v+1;
}

int main(int argc,char** argv) {
    check(argc==2);
    cout<<"block,capped,runs,arcs,wide_constraints,target_unit,excluded_mark,depth2_jump,"
        <<"image_phase_diff_nonunits,wide_visits,image_visits,left_visits,zero_visits,"
        <<"wide_probes,image_probes,left_probes,zero_probes\n";
    for(auto [id,mark]:vector<pair<int,int>>{{0,264045},{2,320807},{85,325088},
                                            {143,802868},{207,205180},{210,791429}}) {
        ifstream f(string(argv[1])+"/block-"+to_string(id)+".L",ios::binary);
        check(bool(f));
        string l(istreambuf_iterator<char>(f),{});
        auto runs=encode_runs(l);
        vector<uint16_t> rec;
        for(auto [w,c]:runs) while(w>0) {
            int n=min(w,127);
            rec.push_back((int(c)<<8)+n);
            w-=n;
        }

        Stats s;
        Geometry geo(runs,s,mark);
        auto ref=geo.overlay();
        int n=int(runs.size()),active=0,units=0;
        size_t i=0;
        Parity online(n);
        V first(n+1);
        struct Tag {int image_index,target,source_byte,target_byte;};
        vector<Tag> jump;
        auto audit=[&](Arc a,int c,int b,int width) {
            auto r=ref.at(i);
            check(a.u==r.u && a.v==r.v && a.x==r.x && a.y==r.y && a.w==r.w);
            check(width==geo.s[a.v].length);
            check(c==(unsigned char)geo.jump[a.u].text[0] && b==(unsigned char)geo.jump[a.v].text[0]);
            ++first[a.u+1];
            if(a.w>=2) {
                online.join(a.u,a.v,(a.x^a.y)&1);
                ++active;
            }
            if(width==1) {
                ++units;
                if(a.x!=mark && a.y!=mark) jump.push_back({int(i),a.v,c,b});
            }
            ++i;
        };
        check(stream(rec,false,audit)==n && i==ref.size());
        // Alternative front format. The second pass now has no access to
        // original records. Independently compare every emitted field again.
        size_t j2=0;
        check(stream(rec,true,[&](Arc a,int c,int b,int w) {
            auto r=ref.at(j2++);
            check(a.u==r.u && a.v==r.v && a.x==r.x && a.y==r.y && a.w==r.w);
            check(w==geo.s[r.v].length && c==(unsigned char)geo.jump[r.u].text[0]
                  && b==(unsigned char)geo.jump[r.v].text[0]);
        })==n && j2==ref.size());
        int chords=0,wide=0,diff=0;
        auto h=phases(geo.s,ref,"wide",chords,wide);
        check(wide==active);
        for(int u=0;u<n;++u) {
            online.root(u);
            diff+=geo.s[u].length>1 && online.d[u]!=h[u];
        }
        check(phases(geo.s,ref,"image",chords,wide)==online.d);

        // Check all depth-two nontrivial annotations, including destinations.
        partial_sum(first.begin(),first.end(),first.begin());
        geo.refine(ref,mark);
        check(count_if(geo.jump.begin(),geo.jump.end(),[](auto& j){return j.text.size()>1;})
              ==long(jump.size()));
        for(auto t:jump) {
            auto& j=geo.jump[geo.image_order[t.image_index]];
            check(j.last==first[t.target] && j.text.size()==2);
            check((unsigned char)j.text[0]==t.source_byte && (unsigned char)j.text[1]==t.target_byte);
        }
        int period=0;
        string expected=direct(l,mark,period);
        V visits,probes;
        for(string policy:{"wide","image","left","zero"}) {
            Stats m;m.depth=1;
            check(decode(runs,mark,m,policy)==expected && m.period==period);
            visits.push_back(m.visits);probes.push_back(m.probes);
        }
        cout<<id<<','<<rec.size()<<','<<n<<','<<i<<','<<active<<','<<units<<','
            <<units-jump.size()<<','<<jump.size()<<','<<diff;
        for(int x:visits)cout<<','<<x;
        for(int x:probes)cout<<','<<x;
        cout<<'\n';
    }
}
