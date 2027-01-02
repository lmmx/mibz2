S=/tmp/claude-0/s/453378708451/scratchpad; C=$S/check/exact
declare -A P=([stock]=/home/user/mibz2 [v2]=$S/wt [fp]=$S/fp [b2]=$S/b2-src [fpb]=$S/fpb [lb]=$S/lb-src [fpl]=$S/fpl)
i=1
for a in stock v2 fp b2 fpb lb fpl; do p=${P[$a]}; rm -rf $C/arms/$a; mkdir -p $C/arms/$a; cp -r $p/src $C/arms/$a/; cp $p/Cargo.toml $p/README.md $C/arms/$a/
sed -i "s/^version = \"0.5.38\"/version = \"0.5.38-$a\"/; s/^crate-type.*/crate-type = [\"rlib\"]/" $C/arms/$a/Cargo.toml; 
python3 -I - $C/arms/$a/Cargo.toml <<'P'
import sys,re
p=sys.argv[1]; s=open(p).read()
s=re.sub(r'(?ms)^\[\[(example|bench|test|bin)\]\].*?(?=^\[|\Z)','',s)
s=re.sub(r'(?ms)^\[dev-dependencies\].*?(?=^\[|\Z)','',s)
open(p,'w').write(s)
P
done
