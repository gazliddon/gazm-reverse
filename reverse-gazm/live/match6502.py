"""Compare flat 6502 images using instruction boundaries from Gazm source facts."""
import argparse
from collections import defaultdict,Counter
import json
from pathlib import Path

# Official NMOS immediate and relative operands remain literal, as do implied opcodes.
LITERAL = {0x09,0x29,0x49,0x69,0xa0,0xa2,0xa9,0xc0,0xc9,0xe0,0xe9,
           0x10,0x30,0x50,0x70,0x90,0xb0,0xd0,0xf0}

def decode(facts,binary,base):
    targets=json.loads(Path(facts).read_text(encoding="utf-8"))['targets']
    if len(targets)!=1 or targets[0]['cpu']!='Cpu6502':
        raise ValueError('Expected a single 6502 target')
    data=Path(binary).read_bytes()
    result={}
    for w in targets[0]['writes']:
        if not w['instruction']: continue
        r=w['logical']
        pc=r['start']
        if w['physical']!=r or not base<=pc<r['end']<=base+len(data) or pc in result:
            raise ValueError('Expected a flat image without overlays')
        b=data[pc-base:r['end']-base]
        if not 1<=len(b)<=3: raise ValueError('Unexpected instruction width')
        literal=len(b)==1 or b[0] in LITERAL
        result[pc]=(len(b),b if literal else b[:1],None if literal else int.from_bytes(b[1:],'little'))
    return result

def seeds(code,k):
    index=defaultdict(list)
    for pc in code:
        p=pc
        key=[]
        for _ in range(k):
            if p not in code: break
            width,token,_=code[p]
            key.append((width,token))
            p+=width
        else: index[tuple(key)].append(pc)
    return index

def matches(left,right,k=8):
    # Only unique windows on both sides can anchor a match. Grow both ways.
    a,b=seeds(left,k),seeds(right,k)
    prev={p+i[0]:p for p,i in left.items()}
    seen=set()
    for key,starts in a.items():
        if len(starts)!=1 or len(b.get(key,()))!=1: continue
        x,y=starts[0],b[key][0]
        if (x,y) in seen: continue
        delta=y-x
        def same(p):
            return p in left and p+delta in right and left[p][:2]==right[p+delta][:2]
        while x in prev and same(prev[x]): x=prev[x]
        p=x
        mapping={}
        reverse={}
        pairs=[]
        collisions=0
        while same(p):
            seen.add((p,p+delta))
            size,_,u=left[p]
            v=right[p+delta][2]
            if u is not None:
                if mapping.setdefault(u,v)!=v or reverse.setdefault(v,u)!=u: collisions+=1
            pairs.append((p,p+delta))
            p+=size
        yield dict(left=x,right=x+delta,length=p-x,instructions=len(pairs),
                   conflicts=collisions,operands=list(mapping.items()),sites=pairs)

def compare(a,b,k=8):
    runs=sorted(matches(a,b,k),key=lambda m:-m['instructions'])
    counts=Counter((side,p[side]) for m in runs for p in m['sites'] for side in (0,1))
    for m in runs:
        m['ambiguous']=any(counts[side,p[side]]>1 for p in m['sites'] for side in (0,1))
    return runs

if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    for side in ('left','right'):
        parser.add_argument(side,nargs=3,metavar='FACTS_BINARY_HEXBASE')
    args=parser.parse_args()
    def load(spec): return decode(*spec[:2],int(spec[2],16))
    print(json.dumps(compare(load(args.left),load(args.right))))
