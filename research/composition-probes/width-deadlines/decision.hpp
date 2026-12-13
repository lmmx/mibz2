// The zero-based level is set after seal has handed only its
// inside maximum to the outer frame. The parent does not call
// the definition at its first appearance.
template<u Arm> struct Decision: own::Writer<5> {
    static_assert(Arm<2);
    void choose(u width_now, u origin) {
        if constexpr(Arm==1) {
            assert(width_now>=2);
            if(width_now<12) ready=std::max(ready,(origin/64)%(13-width_now));
        }
    }
};
static_assert(sizeof(Decision<0>)==sizeof(own::Writer<5>));
static_assert(sizeof(Decision<1>)==sizeof(own::Writer<5>));

// Validation only. A range query over earlier destinations decides
// the new slots independently of the live writer and its stack.
void reference(levels::Meter& q, const V<levels::Stripe>& p, std::ofstream* out){
    q.longest=0;
    for(auto& r:q.refs){
        const auto& z=q.state[r.id];
        const auto w=p[r.id].width;
        assert(w>=2 && z.back+z.length<=r.start);
        auto i=std::lower_bound(q.refs.begin(),q.refs.end(),z.back,
                                [](auto a,u x){return a.start<x;});
        u first=1;
        for(;i!=q.refs.end()&&i->start<z.back+z.length;++i){
            assert(i->start<r.start && p[i->id].width>w);
            assert(i->start+q.state[i->id].length<=z.back+z.length);
            first=std::max(first,i->layer+1);
        }
        const u s=13-std::min(12u,w);
        const u picked=std::max(first,1+(z.back/64)%s);
        assert(r.layer<=picked&&picked<=std::max(r.layer,s)&&picked<=11);
        r.layer=picked;
        q.longest=std::max(q.longest,picked);
        if(out) out->put(char(picked));
    }
}
