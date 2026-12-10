// Compile on the phrase ending just AFTER a delimiter. No delimiter is
// internal to the body. Four consecutive delimiters disable this fast path.
struct After {
    int sep,closed=-1,start=-1,checks=0,counted=0,rawBytes=0,changed=0;
    string pool;
    bool unfinished=false;
    vector<Word> table;
    vector<int> singletons;
    Word prefix{},suffix{};
    explicit After(int s):sep(s) {}
    Word compile(const char *p,int n,bool delimiter) {
        int begin=pool.size(),prev=-1,run=0;
        for(int i=0;i<n+int(delimiter);i++) {
            int v=i<n?Byte(p[i]):sep;
            if(i<n)assert(v!=sep);
            if(run==4) {
                if(i==n)++counted; // separator itself acts as a count
                pool.append(v,char(prev));prev=-1;run=0;
            } else {
                run=v==prev?run+1:1;prev=v;pool.push_back(char(v));
            }
        }
        unfinished|=run==4; // check only after the quartet guard
        rawBytes+=n+int(delimiter);
        return {begin,int(pool.size())-begin};
    }
    void make(const char *p,int n,int dest,int root,int width,int mark,int back) {
        assert(n && Byte(p[0])==sep);
        if(n==1)for(int i=0;i<width;i++)singletons.push_back(dest+i);
        auto w=compile(p+1,n-1,true);table.push_back(w);changed+=w.length!=n;
        if(root<=mark && mark<root+width) {
            assert(closed<0 && back>=0 && back<n);
            closed=dest+mark-root;start=mark;
            prefix=compile(p+n-back,back,true);
            suffix=compile(p+1,n-back-1,false);
        }
    }
    bool safe(const vector<uint32_t>& edges,int bits) {
        const int mask=(1<<bits)-1;
        // Four markers imply three consecutive one-byte returns, and conversely.
        for(int x:singletons) {
            for(int j=0;j<2;j++) {
                x=edges.at(x)&mask;
                ++checks;
                if(table.at(edges.at(x)>>bits).length!=1)break;
                // A length-one compiled full phrase contains just the marker.
                if(j==1)return false;
            }
        }
        return true;
    }
    string consume(const vector<uint32_t>& edges,int bits,uint32_t expected) {
        assert(safe(edges,bits) && "use generic fallback for a marker quartet");
        int mask=(1<<bits)-1;
        assert(closed>=0 && !unfinished);
        array<uint32_t,256> lut{};
        for(unsigned i=0;i<256;i++) {
            uint32_t v=i<<24;
            for(int j=0;j<8;j++)v=v>>31?(v<<1)^0x04c11db7U:v<<1;
            lut[i]=v;
        }
        uint32_t crc=~0u;
        string output;
        auto emit=[&](Word w) {
            auto p=pool.data()+w.offset;
            output.append(p,w.length);
            for(int i=0;i<w.length;i++)crc=(crc<<8)^lut[(crc>>24)^Byte(p[i])];
        };
        emit(prefix);
        int row=start;
        for(int j=1;j<int(edges.size());j++) {
            assert(row!=closed);
            auto e=edges.at(row);emit(table.at(e>>bits));row=e&mask;
        }
        assert(row==closed);
        emit(suffix);
        assert(~crc==expected);
        return output;
    }
};
