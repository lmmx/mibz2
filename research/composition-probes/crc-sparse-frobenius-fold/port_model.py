import re,subprocess
for name,by in (('shipped',64),('five',128),('six',128)):
    for cpu in ('skylake','sapphirerapids','znver3'):
        o=subprocess.run(['llvm-mca','-mcpu='+cpu,'-iterations=400',name+'.s'],capture_output=True,text=True).stdout
        print(name,cpu,'cycles a byte',round(int(re.search(r'Total Cycles:\s+(\d+)',o)[1])/400/by,4))
