"""Rank review opportunities in flat Gazm listings. Standard library only."""
import argparse
from collections import defaultdict
import json
import math
from pathlib import Path
import re

NAME = r'[A-Za-z_]\w*'
DEF = re.compile(rf'^({NAME})(?::|\s+equ\s+)', re.I)
AUTO = re.compile(r'^(?:sub|loc|skip|loop|table|mem|zp|ptr|ptr_hi|data|byte|word)_[0-9a-f]{4,6}$', re.I)
TOK = re.compile(r'(?<![!$\w])\b[A-Za-z_]\w*')
DATA = re.compile(r'^(?:db|dw|byte|word|fcb|fdb|incbin|defb|defw|fcc|ds|defs|rmb)\b', re.I)
STRING = re.compile(r'''"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*' ''',re.X)
NUMBER = re.compile(r'(?<![\w$])(?:\$[\da-fA-F]+|\d+)\b')
CALL = re.compile(r'^\s*(?:jsr|call|bsr)\s+(?:\w+\s*,\s*)?(\w+)', re.I)


def code(line):
    return STRING.sub('""', line).partition(';')[0].rstrip()


def sections(lines):
    """Bound sections at global definitions. Move attached help with its definition."""
    starts = []
    for i, raw in enumerate(lines):
        m = DEF.match(code(raw))
        if not m:
            continue
        start = i
        while start and lines[start-1].lstrip().startswith(';;;'):
            start -= 1
        starts.append((start, i, m[1]))
    for n, (start, i, name) in enumerate(starts):
        end = starts[n+1][0] if n+1 < len(starts) else len(lines)
        tail = code(lines[i])[len(name):].strip()
        body = []
        for j in range(i+1,end):
            s = code(lines[j])
            if re.match(r'^\s*(?:org|macro|include)\b',s,re.I):
                break
            body.append((j+1,lines[j],s.strip()))
        first = next((s for _,_,s in body if s and not s.startswith('!')), '')
        if re.match('equ\\b',tail,re.I):
            kind = 'Equate'
        elif re.match(r':\s*(defs|rmb|ds)\b',tail,re.I):
            kind = 'Variable'
        elif DATA.match(first) or DATA.match(tail.lstrip(': ')):
            kind = 'Table' if name.startswith('table_') or (not name.startswith('mem_') and (sum(bool(DATA.match(x[2])) for x in body)>1 or first.startswith('incbin') or ',' in first)) else 'Data'
        else:
            kind = 'Code' if first else 'Label'
        if kind in ('Equate','Variable'):
            body = []
        yield name,i+1,kind,lines[start:i],body


SHORT_FORMS = set("AI BCD CPU DMA DSP GPU HUD IO IRQ NMI NPC RAM RNG ROM SID SFX UI VIC VBL VBLANK VSYNC CHAR SPR POS VEL".split())
NAME_REVIEW = "Check compressed uppercase name"


def scan(path,cpu,words=None):
    lines = path.read_text().splitlines()
    refs, calls = defaultdict(list),set()
    for i,line in enumerate(lines,1):
        s = code(line)
        m = CALL.match(s)
        if m:
            calls.add(m[1])
        for token in set(TOK.findall(DEF.sub('',s))):
            refs[token].append(i)
    results = []
    for name,line,kind,docs,body in sections(lines):
        issues = []
        def flag(points,reason,at):
            issues.append(dict(points=points,reason=reason,lines=at))
        if kind=='Code' and (name in calls or name.startswith('sub_') or any(re.match(r';;; In\s+',d) for d in docs)):
            kind='Routine'
        executable = kind in ('Code','Routine')
        if (words is not None and executable and re.fullmatch(r'[A-Z][A-Z0-9]*',name)
                and name not in SHORT_FORMS and name.lower() not in words):
            flag(0,NAME_REVIEW,[line])
        if AUTO.fullmatch(name):
            flag(28 if executable else 35,'Address-based name',[line])
        if not any(d[3:].strip().lower() not in ('',name.lower()) for d in docs):
            flag(18 if kind=='Routine' else 15 if kind in ('Code','Equate','Label') else 25,'No definition help',[line])
        if kind=='Routine' and not all(any(re.match(r';;;\s*'+key+r'\b',d,re.I) for d in docs) for key in ('In','Out','Alters')):
            flag(8,'Check inputs, outputs and clobbers',[line])
        auto_locals,operands,literals,instructions=[],[],[],[]
        if executable:
            for j,raw,s in body:
                if not s:
                    continue
                if s.startswith('!'):
                    if AUTO.fullmatch(s[1:].rstrip(':')):
                        auto_locals.append(j)
                    continue
                if DATA.match(s) or s.startswith(('repeat ','}')):
                    continue
                instructions.append(j)
                operand = s.split(None,1)[1] if len(s.split(None,1))>1 else ''
                if any(AUTO.fullmatch(t) or re.fullmatch(r'(?:scratch_(?:ptr|byte)_\w+|temp_(?:(?:ptr|word|dword|u\d+)_)?\d+)',t) for t in TOK.findall(operand)):
                    operands.append(j)
                # Inspect plain numeric operands, not addresses inside symbolic expressions.
                for part in operand.split(','):
                    unit=part.strip().strip('()').lstrip('#<>')
                    if cpu=='z80' and re.fullmatch(r'i[xy][+-].+',unit,re.I):
                        unit=unit[3:]
                    if NUMBER.fullmatch(unit) and int(unit.replace('$','0x'),16 if '$' in unit else 10)>1:
                        literals.append(j)
                        break
            if auto_locals:
                flag(min(12,4+2*len(auto_locals)),'Name local destinations',auto_locals)
            if operands:
                flag(min(12,4+2*len(operands)),'Resolve generated operands or scratch roles',operands)
            if literals:
                flag(min(10,2+len(literals)),'Review numeric operands',literals)
            if len(instructions)>=12 and not any(raw.lstrip().startswith(';') and raw.lstrip('; ').strip() for _,raw,s in body):
                flag(8,'Long block without a purpose comment',[line])
        refs_here=refs[name]
        before=line-len(docs)-2
        if kind in ('Routine','Code','Table') and before>=0 and code(lines[before]).strip() in ('rts','rti','ret','reti'):
            flag(4,'Separate from preceding return',[line])
        score=max(0,100-sum(x['points'] for x in issues))
        # Reach is deliberately capped. Static source occurrences are not runtime frequency.
        reach=min(3,math.log2(1+len(refs_here))/2)
        size=min(2,len(instructions)/24)
        priority=round((100-score)*(1+reach+size))
        results.append(dict(name=name,kind=kind,line=line,score=score,priority=priority,
                            uses=len(refs_here),references=refs_here,instructions=len(instructions),
                            issues=issues,end=body[-1][0] if body else line,help_lines=len(docs)))
    results.sort(key=lambda item: (-item['priority'], item['line']))
    if not results:
        raise ValueError('No global definitions in listing. Use the flat game.gazm file.')
    overall = round(sum(x['score'] for x in results) / len(results), 1)
    top = [dict(rank=n, **item) for n,item in enumerate(results[:5],1) if item['priority']>0]
    return dict(version=2,project=path.parent.name,cpu=cpu,overall_score=overall,
                item_count=len(results),top_five=top,items=results)


def compare(previous, current, renames):
    """Compare stable names only. Never infer a match from a similar line number."""
    if any(previous.get(k) != current.get(k) for k in ('project','cpu','version')):
        raise ValueError('Compare the same project, CPU and scoring version')
    old = {x['name']: x for x in previous['items']}
    new = {x['name']: x for x in current['items']}
    mapping = {k:renames.get(k,k) for k in old}
    if (set(renames)-old.keys() or set(renames.values())-new.keys()
            or len(set(mapping.values()))!=len(mapping)):
        raise ValueError('Unknown name or conflicting rename')
    changes = []
    for a,b in mapping.items():
        if b not in new:
            continue
        if a!=b or old[a]['score']!=new[b]['score']:
            changes.append(dict(before=a,after=b,old=old[a]['score'],new=new[b]['score']))
    return dict(previous_overall=previous.get('overall_score'),changes=changes,unmatched_before=sorted(k for k,v in mapping.items() if v not in new),
                unmatched_after=sorted(new.keys()-set(mapping.values())))


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('listing',type=Path)
    p.add_argument('--cpu',choices=['6502','z80'],required=True)
    p.add_argument('--json',type=Path)
    p.add_argument('--html',type=Path)
    p.add_argument('--before',type=Path,help='Earlier JSON from the same listing')
    p.add_argument('--rename',action='append',default=[],metavar='OLD=NEW')
    p.add_argument('--dictionary',type=Path,help='One word per line for advisory uppercase code name checks')
    args=p.parse_args()
    words={w.strip().lower() for w in args.dictionary.read_text(errors='replace').splitlines()} if args.dictionary else None
    result=scan(args.listing.resolve(),args.cpu,words)
    if args.rename and not args.before:
        p.error('--rename needs --before')
    if args.before:
        try:
            renames=dict(x.split('=',1) for x in args.rename)
            result['comparison']=compare(json.loads(args.before.read_text()),result,renames)
        except ValueError as error:
            p.error(str(error))
        diff=result['comparison']
        for row in diff['changes']:
            print(row['before'],row['old'],'->',row['after'],row['new'])
        print('Unmatched definitions:',len(diff['unmatched_before']),'old,',len(diff['unmatched_after']),'new')
    if args.json:
        args.json.write_text(json.dumps(result,indent=2)+'\n')
    if args.html:
        data=dict(result,source=args.listing.read_text().splitlines())
        template=Path(__file__).with_name('readability.html').read_text()
        args.html.write_text(template.replace('@@REPORT@@',json.dumps(data).replace('<',r'\u003c')))
    print(f"{result['project']}  {result['overall_score']:.1f}/100 overall  ({result['item_count']} items)")
    print('Top 5 review targets by priority')
    for item in result['top_five']:
        print(f"{item['rank']}. {item['name']}  {item['score']}/100  priority {item['priority']}  line {item['line']}")


if __name__=='__main__':
    main()
