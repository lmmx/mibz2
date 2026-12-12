from paidclock import read,report

names=["Dkeep","P8","C6","S32","L128","M128","M256","H256","H16","C6H"]
if __name__ == "__main__":
    report(read("deckpay",10),names,[(1,0),(2,0)]+[(m,1) for m in range(3,9)]+[(9,2),(7,0),(7,3),(7,4),(7,5),(7,6),(8,7)])
