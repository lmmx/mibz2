// Included inside Dictionary::build with the initial lists still untouched.
// Independent batched elimination. Record a witness for every ordinary step.
using Step = array<int,5>; // x,y,width x,width y,assigned word
vector<Step> trace;
auto batched=nodes;
int nil=int(nodes.size());
vector<array<int,2>> prev(nil+1),next(nil+1);
auto link=[&](int a,int b,int side){
    next[a][side]=b;prev[b][side]=a;direct_sets+=2;
};
for(int side:{0,1}) {
    int p=nil;
    for(int x:sides[side]) {link(p,x,side);p=x;}
    link(p,nil,side);
}
direct_sets=0;
auto rules2=r;
int left=c.n;
while(left) {
    int x=prev[nil][0],y=prev[nil][1];
    assert(x!=y); // primitive blocks
    int s=batched[x].w<=batched[y].w ? 0:1;
    int win=s?x:y;
    int head=next[win][s],tail=prev[nil][s],j=tail;
    assert(head!=nil);
    int width=batched[win].w, w=batched[win].id, count=0, turns=0;
    int strict_tail=tail, strict_turns=0;
    for(;;) {
        int lose=j, d=batched[lose].w;
        if(d>width || (s && d==width))break; // equality moves only side 0
        int a=s?win:lose,b=s?lose:win;
        int l=s?w:batched[lose].id,t=s?batched[lose].id:w;
        int word=l+t;
        if(l && t) {
            word=int(rules2.size());
            int n=rules2.at(l).len+rules2.at(t).len;
            rules2.push_back({l,t,n});
            if(n<16)++short_rules;
        }
        batched[lose].id=word;
        trace.push_back({a,b,s?width:d,s?d:width,word});
        width-=d;left-=d;
        ++count;
        assert(left>=0);
        if(j==head){j=tail;++turns;}else j=prev[j][s];
        if(width) {
            strict_reentry+=count>1 && lose==tail;
            strict_tail=j;
            strict_turns=turns;
        }
        if(!width || !left)break;
    }
    assert(count);
    ++batches;
    strict_wrapped+=strict_turns>0;
    int strict=count-int(!width);
    strict_steps[s]+=strict;
    strict_phases[s]+=strict>0;
    strict_rotations[s]+=strict_tail!=tail;
    strict_single[s]+=strict==1;
    combined+=(strict && !width);
    max_batch=std::max(max_batch,count);
    singles+=count==1;
    wrapped+=turns>0;
    if(j!=tail) {
        // j is the new tail. Insert its old suffix after win in forward order.
        link(width?win:prev[win][s],next[j][s],s);
        link(tail,head,s);
        link(j,nil,s);
        ++rotations;
    }
    if(!width) {
        assert(!s);
        if(j==tail)link(prev[win][s],head,s);
        else ++rotated_ties;
        link(prev[win][1],nil,1);
        ++ties;
    }
    batched[win].w=width;
}
steps=int(trace.size());
assert(direct_sets==6*rotations+4*ties-2*rotated_ties);
int checked=0;
