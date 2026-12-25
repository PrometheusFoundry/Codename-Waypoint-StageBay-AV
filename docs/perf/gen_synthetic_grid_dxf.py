import sys
src=open('fixtures/synthetic/dxf/synthetic-ballroom-mm-r2018.dxf').read().split('\n')
i=[k for k,l in enumerate(src) if l=='ENTITIES'][0]
head='\n'.join(src[:i-3])+'\n'
h=[0x100000]
def hd():
    h[0]+=1; return '%X'%h[0]
def g(c,v): return '%3d\n%s\n'%(c,v)
def line(layer,x1,y1,x2,y2):
    return g(0,'LINE')+g(5,hd())+g(330,'17')+g(100,'AcDbEntity')+g(8,layer)+g(100,'AcDbLine')+g(10,x1)+g(20,y1)+g(30,0.0)+g(11,x2)+g(21,y2)+g(31,0.0)
def lw(layer,pts):
    s=g(0,'LWPOLYLINE')+g(5,hd())+g(330,'17')+g(100,'AcDbEntity')+g(8,layer)+g(100,'AcDbPolyline')+g(90,len(pts))+g(70,0)
    for x,y in pts: s+=g(10,x)+g(20,y)
    return s
def ins(layer,blk,x,y,tag):
    return (g(0,'INSERT')+g(5,hd())+g(330,'17')+g(100,'AcDbEntity')+g(8,layer)+g(100,'AcDbBlockReference')+g(66,1)+g(2,blk)+g(10,x)+g(20,y)+g(30,0.0)
      +g(0,'ATTRIB')+g(5,hd())+g(330,'17')+g(100,'AcDbEntity')+g(8,'0')+g(100,'AcDbText')+g(10,x)+g(20,y-150)+g(30,0.0)+g(40,100.0)+g(1,tag)+g(100,'AcDbAttribute')+g(2,'TAG')+g(70,0)
      +g(0,'SEQEND')+g(5,hd())+g(330,'17')+g(100,'AcDbEntity')+g(8,layer))
def text(layer,x,y,t):
    return g(0,'TEXT')+g(5,hd())+g(330,'17')+g(100,'AcDbEntity')+g(8,layer)+g(100,'AcDbText')+g(10,x)+g(20,y)+g(30,0.0)+g(40,100.0)+g(1,t)
G=int(sys.argv[1]); out=sys.argv[2]
b=[g(0,'SECTION')+g(2,'ENTITIES')]
for i in range(G):
    for j in range(G):
        x,y=j*1000.0,i*1000.0
        if j<G-1: b.append(line('AV-CABLE-ROUTE',x,y,x+1000.0,y))
        if i<G-1: b.append(line('AV-CABLE-ROUTE',x,y,x,y+1000.0))
        if (i*G+j)%7==0: b.append(ins('AV-EQUIP','AV_SPKR',x,y,'SPK-%d'%(i*G+j)))
        if (i*G+j)%5==0: b.append(lw('A-WALL',[(x,y),(x+500.0,y),(x+500.0,y+500.0),(x,y+500.0)]))
        if (i*G+j)%11==0: b.append(text('A-WALL',x,y,'NOTE %d'%(i*G+j)))
b.append(g(0,'ENDSEC')+g(0,'EOF'))
open(out,'w').write(head+''.join(b))
