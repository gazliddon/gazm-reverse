"""Rank review opportunities in Gazm projects and flat listings. Standard library only."""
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


def scan(path,cpu,words=None,lines=None):
    if lines is None:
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
    if any(previous.get(k) != current.get(k) for k in ('project','cpu','version','exclude')):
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


CPUS={'Cpu'+kind:kind.lower() for kind in ('6809','6800','6502','65c02','Z80','68000')}
CPUS['CpuJagrisc']='jrisc'
INCLUDE=re.compile(r"""^\s*\.?include\s+(['"])(.*?)\1""",re.I)


def project_listing(path,target=None,exclude=()):
    """Read each source once. This is a source review, not macro expansion."""
    try:
        import tomllib
    except ImportError as exc:
        raise ValueError("Gazm project files require Python 3.11 or later") from exc
    import os
    config=tomllib.loads(path.read_text())
    targets=config.get('targets') or [config.get('opts',{})]
    choices={item.get('name','main'):item for item in targets}
    if len(choices)!=len(targets):
        raise ValueError('Duplicate target name')
    if target is None:
        target=next(iter(choices))
    if target not in choices:
        raise ValueError('Select --target from '+', '.join(choices))
    opts=choices[target]
    cpu=opts.get('cpu','Cpu6809')
    if cpu not in CPUS or not opts.get('project-file'):
        raise ValueError('Expected a Gazm target with a supported CPU and project-file')
    variables={**config.get('vars',{}),**opts.get('vars',{})}
    def expand(name):
        def resolve(m):
            if m[1] not in variables:
                raise ValueError('Unknown path variable '+m[0])
            return str(variables[m[1]])
        return re.sub(r'\$\(([^)]+)\)',resolve,name)
    root=path.parent.resolve()
    entry=(root/expand(opts['project-file'])).resolve()
    seen=set()
    lines,locations,files=[],[],[]
    def visit(file):
        short=Path(os.path.relpath(file,root))
        if file in seen or any(short.match(pattern) for pattern in exclude):
            return
        seen.add(file)
        files.append(short.as_posix())
        for n,line in enumerate(file.read_text().splitlines(),1):
            match=INCLUDE.match(line)
            if not match and re.match(r'^\s*\.?include\s+',line,re.I):
                raise ValueError(f'{short}:{n} requires a literal include path')
            if match:
                rel=expand(match[2])
                candidates=[base/rel for base in (entry.parent,root,file.parent)]
                found=next((f for f in candidates if f.is_file()),None)
                if found is None:
                    raise ValueError(f'{short}:{n} missing include {rel}')
                visit(found.resolve())
            else:
                lines.append(line)
                locations.append((short.as_posix(),n))
    visit(entry)
    return CPUS[cpu],target,lines,locations,files


def attach_profile(result, lines, locations, root, report, test_name):
    """Join executed addresses to verified source lines, never by symbol alone."""
    if 'target' not in result:
        raise ValueError('Use a Gazm project when importing a profile')
    for key in ('target', 'cpu'):
        if report.get(key) != result[key]:
            raise ValueError(f'Profile {key} does not match the selected project target')
    tests = [t for t in report['tests'] if test_name is None or t['name'] == test_name]
    if len(tests) != 1:
        raise ValueError('Select one exact --test name from the profile')
    test = tests[0]
    if not test.get('ok') or not test.get('profile'):
        raise ValueError('Expected a passing routine test with --profile')
    if sum(r['cycles'] for r in test['profile']) != test['cycles']:
        raise ValueError('Incomplete instruction profile')
    index = {((root / file).resolve(), n): i for i, (file, n) in enumerate(locations, 1)}
    blocks = {n: item for item in result['items'] if item['kind'] in ('Code','Routine')
              for n in range(item['line'], item['end'] + 1)}
    routines = {r['entry']: r for r in test.get('routines', [])}
    mapped = 0
    for row in test['profile']:
        if not row.get('file') or not row.get('line'):
            continue
        at = index.get(((root / row['file']).resolve(), row['line']))
        if not at or at not in blocks:
            continue
        if lines[at-1].strip() != row['source']:
            raise ValueError(f"Stale profile at {row['file']}:{row['line']}. Rebuild and reprofile.")
        item = blocks[at]
        detail = item.setdefault('measurement', dict(cycles=0, instructions=[], entries=[]))
        detail['cycles'] += row['cycles']
        mapped += row['cycles']
        detail['instructions'].append(dict(line=at, pc=row['pc'], hits=row['hits'],
            cycles=row['cycles'], suggestion=row.get('suggestion')))
        if row['pc'] in routines:
            detail['entries'].append(routines[row['pc']])
    if not mapped:
        raise ValueError('No matching executable lines. Check the source tree and target.')
    result['profile'] = dict(test=test['name'], cycles=test['cycles'], mapped=mapped,
                             unmapped=test['cycles']-mapped)
    for item in result['items']:
        if 'measurement' not in item or result['cpu']!='6809':
            continue
        detail=item['measurement']
        executed=[lines[r['line']-1].split(';')[0].strip().lower() for r in detail['instructions']]
        hints=[]
        if any(re.match(r'(?:pulu|pshu)\b',s) for s in executed):
            hints.append('U is already a data stack. Check mask order and byte count before changing the record layout. Leave S available for interrupts.')
        indexed=[s for s in executed if re.match(r'ld[abdxyu]\s+[^,]*,[xyu]$',s)]
        if len(indexed)>=3:
            hints.append('Check whether these loads read adjacent fields through one live cursor. Compare indexed loads with PULU on the same layout. Include cursor setup and clobbers.')
        if any(re.match(r'(?:cmp[duxy]|ld[adu])\s+[a-z_]\w*$',s) for s in executed):
            hints.append('Check direct-page placement for frequently accessed variables. Verify runtime DP at every entry before selecting SETDP.')
        detail['review']=hints


def review(path,cpu=None,target=None,exclude=(),words=None,profile=None,test_name=None):
    if path.is_dir():
        path=path/'gazm.toml'
    if path.suffix.lower()!='.toml':
        if not cpu or target or exclude or profile is not None:
            raise ValueError('Use --cpu for a flat listing or pass gazm.toml for project options')
        return scan(path,cpu,words),path.read_text().splitlines()
    detected,target,lines,locations,files=project_listing(path,target,exclude)
    if cpu and cpu!=detected:
        raise ValueError(f'{target} uses {detected}, conflicting with --cpu {cpu}')
    result=scan(path,detected,words,lines)
    result.update(project=f'{path.parent.name} ({target})',target=target,files=files,exclude=list(exclude))
    for item in result['items']+result['top_five']:
        item['file'],item['source_line']=locations[item['line']-1]
    if profile is not None:
        attach_profile(result,lines,locations,path.parent,profile,test_name)
    return result,lines


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('listing',type=Path,nargs='?',default=Path('gazm.toml'))
    p.add_argument('--cpu',choices=sorted(CPUS.values()))
    p.add_argument('--target',help='Named target (default: first declared)')
    p.add_argument('--exclude',action='append',default=[],help='Skip matching project sources, e.g. generated files')
    p.add_argument('--profile-json',type=Path,help='Gazm test --profile --json result')
    p.add_argument('--test',help='Exact test name in the profile')
    p.add_argument('--json',type=Path)
    p.add_argument('--html',type=Path)
    p.add_argument('--before',type=Path,help='Earlier JSON from the same listing')
    p.add_argument('--rename',action='append',default=[],metavar='OLD=NEW')
    p.add_argument('--dictionary',type=Path,help='One word per line for advisory uppercase code name checks')
    args=p.parse_args()
    words={w.strip().lower() for w in args.dictionary.read_text(errors='replace').splitlines()} if args.dictionary else None
    if args.test and not args.profile_json:
        p.error('--test requires --profile-json')
    try:
        report=json.loads(args.profile_json.read_text()) if args.profile_json else None
        result,lines=review(args.listing.resolve(),args.cpu,args.target,args.exclude,words,report,args.test)
    except (ValueError,OSError,KeyError,TypeError) as error:
        p.error(str(error))
    if 'target' in result:
        print(f"{result['target']} · {result['cpu']} · {len(result['files'])} source files")
    if 'profile' in result:
        info=result['profile']
        print(f"{info['test']} · {info['mapped']} of {info['cycles']} measured cycles mapped to source")
        hot=sorted((x for x in result['items'] if 'measurement' in x),key=lambda x:-x['measurement']['cycles'])
        for x in hot[:5]:
            print(f"{x['name']}  {x['measurement']['cycles']} cycles  {x['file']}:{x['source_line']}")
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
        data=dict(result,source=lines)
        template=Path(__file__).with_name('readability.html').read_text()
        args.html.write_text(template.replace('@@REPORT@@',json.dumps(data).replace('<',r'\u003c')))
    print(f"{result['project']}  {result['overall_score']:.1f}/100 overall  ({result['item_count']} items)")
    print('Top 5 review targets by priority')
    for item in result['top_five']:
        where=f"{item['file']}:{item['source_line']}" if 'file' in item else f"line {item['line']}"
        print(f"{item['rank']}. {item['name']}  {item['score']}/100  priority {item['priority']}  {where}")


if __name__=='__main__':
    main()
