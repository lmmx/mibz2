// Exhaust the seam and marker guard independently of LF routing.
// Also drive the full constructor on all primitive cases in this test.
#include <sstream>
#define main forest_reader_main
#include "forest.cpp"
#undef main
#ifdef NDEBUG
#error "keep assertions enabled"
#endif
int main() {
    int valid=0,quartet=0,fast=0,count=0,primitive=0;
    ostringstream ignored;
    auto out=cout.rdbuf(ignored.rdbuf());
    const int sep=':';
    for(int n=1,num=3;n<=10;n++,num*=3)for(int t=0;t<num;t++) {
        string text;vector<int> at;
        for(int j=0,r=t;j<n;j++,r/=3) {
            text+=string("a:\0",3)[r%3];
            if(text.back()==sep)at.push_back(j);
        }
        if(at.empty())continue;
        string plain;
        bool ok=true;
        for(int j=0;j<n;){
            char b=text[j++];int k=1;
            while(k<4 && j<n && text[j]==b) {++j;++k;}
            if(k==4) {
                if(j==n){ok=false;break;}
                k+=Byte(text[j++]);
            }
            plain.append(k,b);
        }
        if(!ok)continue;
        valid++;
        uint32_t crc=~0u;
        for(Byte b:plain) {
            crc^=uint32_t(b)<<24;
            for(int j=0;j<8;j++)crc=crc>>31?(crc<<1)^0x04c11db7U:crc<<1;
        }
        After a(sep);
        vector<uint32_t> edges;
        int m=at.size();
        for(int j=0;j<m;j++) {
            int z=(j+1)%m;
            string w=(text+text).substr(at[j],at[z]+(z?0:n)-at[j]);
            a.make(w.data(),int(w.size()),j,z,1,0,at[0]);
            edges.push_back((j<<8)|z);
        }
        bool four=(text+text+text+text).find("::::")!=string::npos;
        assert(a.safe(edges,8)==!four);
        if(four){quartet++;continue;}
        fast++;count+=a.counted>0;
        assert(a.consume(edges,8,~crc)==plain);
        vector<string> rot;
        for(int j=0;j<n;j++)rot.push_back((text+text).substr(j,n));
        sort(rot.begin(),rot.end());
        if(adjacent_find(rot.begin(),rot.end())!=rot.end())continue;
        primitive++;
        Column c;c.n=n;c.crc=~crc;
        array<int,257> start{};
        for(Byte v:text)++start[v+1];
        partial_sum(start.begin(),start.end(),start.begin());
        for(int i=0;i<n;i++) {
            if(rot[i]==text)c.primary=i;
            int b=Byte(rot[i].back());
            if(i && c.runs.back().symbol==b)c.runs.back().len++;
            else c.runs.push_back({i,start[b],1,b});
            start[b]++;
        }
        test(c,primitive,sep);
        ignored.str("");
    }
    cout.rdbuf(out);
    cout<<"valid_marked="<<valid<<" reject_quartet="<<quartet
        <<" direct="<<fast<<" count_at_marker="<<count<<" primitive_forest="<<primitive<<"\n";
}
