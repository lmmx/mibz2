// Appended after Horizon's Row declaration. Each record mirrors the four u32s
// constructed by endpoint.rs::join on the little-endian pinned target.
#include <map>
#include <set>
using Record = array<uint32_t,4>;
// Stream is the little-endian observation produced by absorb/trace.py.
static ifstream rust_events;
static uint32_t read_event(){
    uint32_t word=0;
    rust_events.read(reinterpret_cast<char*>(&word),sizeof(word));
    assert(rust_events);
    return word;
}
struct Spelling {
    const vector<Rule>& rules;
    vector<Record> records;
    map<string,long long> counts[2]; // singleton and multi-cut groups
    bool witnessed=false;
    Spelling(const vector<Rule>& source,int rows,int retained):rules(source),records(source.size()) {
        if(const char* file=getenv("SPELLING_RUST_EVENTS")){
            if(!rust_events.is_open()) rust_events.open(file,ios::binary);
            assert(read_event()==0xfeed0071 && read_event()==unsigned(rows) && read_event()==unsigned(retained));
            read_event(); // initial node count
        }
        for(int id=1;id<=256;++id) records[id][0]=id-1;
        for(size_t id=257;id<rules.size();++id){
            const auto& rule=rules[id];
            assert(rule.x>0 && rule.y>0 && size_t(max(rule.x,rule.y))<id);
            assert(rule.len==rules[rule.x].len+rules[rule.y].len);
            records[id]=record(rule.x,rule.y);
        }
    }
    unsigned handle(int id) const {
        return id ? (unsigned(min(rules[id].len,1023))<<22) | unsigned(id) : 0;
    }
    void compare_event(const Row& row,int x,int y,int result) const {
        if(!rust_events.is_open()) return;
        auto first=read_event(),second=read_event();
        assert(first && second && first!=second);
        for(int s:{0,1}) assert(read_event()==unsigned(row.end-row.at[s]+row.v[s].width));
        assert(read_event()==handle(x) && read_event()==handle(y) && read_event()==handle(result));
        if(x && y) for(auto word:records[result]) assert(read_event()==word);
    }
    Record record(int x,int y) const {
        unsigned len=rules[x].len+rules[y].len;
        if(len>=16) return {unsigned(x),unsigned(y),len,UINT32_MAX};
        Record out{};
        int pos=0;
        for(int child:{x,y}) for(int b=0;b<rules[child].len;++b,++pos){
            unsigned byte=(records[child][b/4]>>(8*(b%4)))&255;
            out[pos/4]|=byte<<(8*(pos%4));
        }
        out[3]|=len<<24;
        return out;
    }
    void group(const array<Row,8>& cells,int k,int before,int first_step,int group_id,int block){
        auto& c=counts[k>1]; ++c["groups"]; c["cuts"]+=k;
        map<pair<int,int>,int> seen;
        set<int> sides[2], distinct_sides[2][2];
        int id=before;
        for(int i=0;i<k;++i){
            int child[2]={cells[i].v[0].word,cells[i].v[1].word};
            int x=child[0],y=child[1];
            if(max(x,y)>=before) ++c["uses_group_result"];
            assert(x<before && y<before);
            compare_event(cells[i],x,y,x && y?id:x+y);
            if(!x || !y){
                ++c[!x && !y?"both_empty":!x?"empty_left":"empty_right"];
                continue;
            }
            assert(rules[id].x==x && rules[id].y==y);
            bool in=rules[id].len<16;
            string kind=in?"inline":"long";
            ++c[kind]; ++c["entry_births"];
            auto [it,fresh]=seen.emplace(make_pair(x,y),id);
            Record value=fresh?record(x,y):records[it->second];
            assert(value==records[id]);
            if(!fresh) ++c[kind+"_repeat_pair"];
            for(int side:{0,1}){
                string name=side?"right":"left";
                if(!sides[side].insert(child[side]).second) ++c["repeat_"+name];
                // Among distinct pairs of this birth type, reuse each side
                // independently. Literals need no arena payload read.
                if(fresh && !distinct_sides[side][in].insert(child[side]).second){
                    ++c[kind+"_fixed_"+name];
                    if(child[side]>256) ++c[kind+"_fixed_rule_"+name];
                }
            }
            if(!witnessed && fresh) for(auto [p,previous]:seen){
                if(previous==id || (p.first!=x && p.second!=y) || records[id]==records[previous]) continue;
                cerr<<"first fixed operand, different record: block="<<block<<" group="<<group_id
                    <<" step="<<first_step+i<<" previous="<<previous<<"("<<p.first<<","<<p.second
                    <<") current="<<id<<"("<<x<<","<<y<<") lengths="<<rules[previous].len<<","<<rules[id].len<<"\n";
                witnessed=true;break;
            }
            ++id;
        }
    }
    void finish(int block,int steps) const {
        if(rust_events.is_open()){
            assert(read_event()==0 && read_event()==unsigned(steps));
            while(read_event()) for(int i=0;i<4;++i) read_event(); // band records
            if(block==232) assert(rust_events.peek()==EOF);
        }
        for(int multi:{0,1}) for(const auto& kv:counts[multi])
            cout<<block<<','<<multi<<','<<kv.first<<','<<kv.second<<'\n';
    }
};
