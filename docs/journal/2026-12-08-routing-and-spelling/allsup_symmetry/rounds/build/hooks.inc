struct Forest {
    long queries=0, nodes=0;
    int deepest=0;
};
struct Trace {
    Forest join,final;
    bool flatten=false;
    long extensions=0, mutations=0, cmp=0, at_cmp=0, bisect=0, routes=0;
    long greedy=0, components=0, tree_mates=0, wire=0;
    int longest_mate=0;
    int cost[17]{};

    void write(int depth) const {
        if(depth==1)
            cerr<<"depth,join_queries,join_nodes,join_max_hops,final_queries,final_nodes,final_max_hops,"
                  "jump_extensions,map_mutations,map_cmps,at_cmps,route_cmps,route_reads,"
                  "mate_tests,colour_components,colour_tree_mates,colour_max_mates,wire_steps,refill4,refill8\n";
        cerr<<depth<<','<<join.queries<<','<<join.nodes<<','<<join.deepest
            <<','<<final.queries<<','<<final.nodes<<','<<final.deepest
            <<','<<extensions<<','<<mutations<<','<<cmp<<','<<at_cmp<<','<<bisect<<','<<routes
            <<','<<greedy<<','<<components<<','<<tree_mates<<','<<longest_mate
            <<','<<wire<<','<<cost[4]<<','<<cost[8]<<'\n';
    }
} t;
struct CountLess {
    bool operator()(int a,int b) const { ++t.cmp; return a<b; }
};
