from programmed import report,read
import sys
arms=['D','0dense','0','1','2','3']
report(read(sys.argv[1],len(arms)),arms,[(2,1),(3,2),(4,3),(5,4),(5,2)])
