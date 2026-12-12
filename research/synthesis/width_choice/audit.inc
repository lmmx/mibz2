    void audit(const Bytes&loan)const{
        static_assert(Audit);
        assert(loan.size()==size&&obs.origins.size()==env.c.frames);
        for(auto [i,p]:obs.origins){
            auto&t=env.p[i];auto l=t.length;u j=size-p;
            assert(t.mass&&l<=j);
            auto expected=sliced.apply(0,loan.data()+j-l,l);
            if(l<=8){
                auto v=word(t);
                assert(expected==finish(_mm_cvtsi64_si128(std::bit_cast<i64>(v))));
                for(u a=0;a<l;a++)assert(b(v>>(8*a))==loan[j-1-a]);
            }else{
                assert(expected==finish(value(t.cut)));
                if(l<=B){for(u a=0;a<l;a++)assert(book.fresh[t.donor+a]==loan[j-1-a]);}
                else assert(p==t.donor);
            }
        }
        for(u i=0;i<ends.size();i++){
            auto&t=book.seg[i];
            assert(C::unseeded(ends[i])==sliced.apply(0,loan.data()+t.at,t.n));
        }
        assert(~sliced.apply(~0u,loan.data(),size)==algebra.end(s,h));
    }
    wide bytes()const{return sizeof(C::Check)*ends.size()+sizeof(C::States)*env.c.depth+sizeof(hist);}
};
}
