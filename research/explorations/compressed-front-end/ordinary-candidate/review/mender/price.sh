export JOIN=/home/user/mibz2/target/cfe-wt4/research/explorations/compressed-front-end/join PYTHONDONTWRITEBYTECODE=1
cd /home/user/mibz2/target/cfe-text; W=b/price; rm -rf $W; mkdir -p $W/bin; rm -f w/price-*
python3 candidate/make.py --marks $W/tree 2>&1 | tail -3; (cd $W/tree; CARGO_TARGET_DIR=/home/user/mibz2/target/cfe-text/$W/build nice cargo build --release --example cfe --offline -j 3 2>&1 | grep -E "^error|Finished"); cp $W/build/release/examples/cfe $W/bin/ours-cfe; rm -rf $W/build $W/tree
cd /home/user/mibz2; export TOP=$PWD; T=target/cfe-text
for c in ${CS:-text cargo}; do nice sh $T/candidate/price.sh $T/b/price ours $c 10 11 -- l3=90 > $T/w/price-$c.txt 2>&1; done; echo done > $T/w/price-done
