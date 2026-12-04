#!/usr/bin/env python3
"""Local draft generation and explicitly authorized GitHub issue publishing."""
import argparse, csv, hashlib, json, re, subprocess, sys
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
PLAN=ROOT/'docs/planning'
DRAFT=ROOT/'docs/agent/issue-drafts'
DEPS=DRAFT/'dependencies.json'
STAGED=DRAFT/'staged-prerequisites.json'
MARK=re.compile(r'<!-- cna-task:(P\d{2}-\d{2}) -->')
TITLE=re.compile(r'^\[(P\d{2}-\d{2})\] ')
HEADINGS=['Objective / player behavior','Source paths, rule cases, data and errata/rulings','Prerequisites and gate','Implementation steps','Inputs, outputs, validation and state transitions','Exceptional cases and privacy','Unit, integration, E2E and replay tests','Independent expected-value evidence','Acceptance checklist','Non-goals and blockers']

def rows():
    with (PLAN/'Development_Backlog.csv').open(encoding='utf-8-sig',newline='') as f:
        items=list(csv.DictReader(f))
    assert len(items)==145 and len({r['task_id'] for r in items})==145, 'Unexpected backlog inventory'
    return items

def prepare():
    DRAFT.mkdir(parents=True,exist_ok=True)
    items=rows(); deps={}
    for r in items:
        i=r['task_id']; phase=int(r['phase'][1:]); deps[i]=[x['task_id'] for x in items if int(x['phase'][1:])==phase-1]
        file=DRAFT/f'{i}.md'
        if file.exists(): continue
        action=r['action_and_acceptance']; title=action.split('. ')[0].strip()[:100].rstrip('.')
        parts=[f'# [{i}] {title}',f'<!-- cna-task:{i} -->',f'## Roadmap requirement\n{action}']
        parts.extend(f'## {h}\nTODO(CODEX): write specific, source-grounded details for {i}.' for h in HEADINGS)
        file.write_text('\n\n'.join(parts)+'\n',encoding='utf-8')
    if not DEPS.exists(): DEPS.write_text(json.dumps(deps,indent=2)+'\n',encoding='utf-8')
    print(f'{len(items)} draft paths prepared; existing files preserved. Enrich before publishing.')

def validate_graph(deps, ids, stage_ids=(), stage_dependencies=None):
    if set(deps) != ids:
        raise ValueError('Dependency keys differ from backlog')
    stage_ids = set(stage_ids)
    if stage_ids & ids:
        raise ValueError('Staged prerequisite IDs overlap backlog tasks')
    stage_dependencies = stage_dependencies or {}
    if set(stage_dependencies) - stage_ids:
        raise ValueError('Staged dependency keys differ from staged prerequisites')
    allowed_ids = ids | stage_ids
    seen = set()
    active = set()

    def visit(n):
        if n in active:
            raise ValueError(f'Dependency cycle at {n}')
        if n in seen:
            return
        active.add(n)
        children = stage_dependencies.get(n, []) if n in stage_ids else deps[n]
        if (
            not isinstance(children, list)
            or any(not isinstance(child, str) for child in children)
            or len(set(children)) != len(children)
            or not set(children) <= allowed_ids
        ):
            raise ValueError(f'Invalid prerequisites for {n}')
        for child in children:
            visit(child)
        active.remove(n)
        seen.add(n)

    for node in sorted(allowed_ids):
        visit(node)

def validate():
    items=rows(); ids={r['task_id'] for r in items}; deps=json.loads(DEPS.read_text(encoding='utf-8'))
    stages=json.loads(STAGED.read_text(encoding='utf-8'))
    if not isinstance(stages,dict) or not stages: raise ValueError('Staged prerequisite registry must be a nonempty object')
    for stage_id,stage in stages.items():
        if not re.fullmatch(r'P\d{2}-\d{2}A',stage_id) or not isinstance(stage,dict): raise ValueError(f'Invalid staged prerequisite {stage_id}')
        if stage.get('parent_task') not in ids: raise ValueError(f'{stage_id}: unknown parent task')
        if not isinstance(stage.get('title'),str) or not stage['title'].strip(): raise ValueError(f'{stage_id}: missing title')
        if not isinstance(stage.get('evidence_paths'),list) or not stage['evidence_paths'] or not all((ROOT/p).is_file() for p in stage['evidence_paths']): raise ValueError(f'{stage_id}: evidence path missing')
        if not isinstance(stage.get('checks'),list) or not stage['checks'] or not all(isinstance(x,str) and x for x in stage['checks']): raise ValueError(f'{stage_id}: missing verification commands')
        if not isinstance(stage.get('non_claim'),str) or not stage['non_claim'].strip(): raise ValueError(f'{stage_id}: missing non-claim')
    stage_dependencies = {
        stage_id: stage.get('prerequisites', [])
        for stage_id, stage in stages.items()
    }
    validate_graph(deps, ids, stages, stage_dependencies)
    errors=[]
    for r in items:
        i=r['task_id']; file=DRAFT/f'{i}.md'
        if not file.exists(): errors.append(f'{i}: missing');continue
        s=file.read_text(encoding='utf-8'); lines=s.splitlines()
        if not lines or not lines[0].startswith(f'# [{i}] ') or MARK.findall(s)!=[i]: errors.append(f'{i}: bad identity')
        if 'TODO(CODEX)' in s: errors.append(f'{i}: incomplete placeholders')
        if r['action_and_acceptance'] not in s: errors.append(f'{i}: original requirement lost')
        for h in HEADINGS:
            m=re.search(r'^## '+re.escape(h)+r'\s*\n(.*?)(?=^## |\Z)',s,re.M|re.S)
            if not m or len(m.group(1).strip())<15: errors.append(f'{i}: missing/empty {h}')
        if deps[i] and not all(x in s for x in deps[i]): errors.append(f'{i}: draft does not mention manifest dependencies')
    if errors: raise ValueError('\n'.join(errors[:35])+f'\n{len(errors)} total draft validation errors')
    print(f'{len(items)} drafts structurally valid; content and rule accuracy still require review.')

def run(*args):
    p=subprocess.run(args,cwd=ROOT,text=True,encoding='utf-8',capture_output=True)
    if p.returncode: raise RuntimeError(f'{args[0]} {args[1]} failed ({p.returncode}); check auth, network and permissions; no automatic retry.\n{p.stderr[:500]}')
    return p.stdout

def verify_repo(repo):
    if not re.fullmatch(r'[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+',repo): raise ValueError('Use OWNER/REPO')
    origin=run('git','remote','get-url','origin').strip()
    m=re.fullmatch(r'(?:https://github\.com/|git@github\.com:|ssh://git@github\.com/)([^/]+/[^/]+?)(?:\.git)?/?',origin)
    if not m or m.group(1).lower()!=repo.lower(): raise ValueError('Explicit repo does not match github.com origin')
    data=json.loads(run('gh','repo','view',repo,'--json','nameWithOwner,hasIssuesEnabled,visibility'))
    if data['nameWithOwner'].lower()!=repo.lower() or not data['hasIssuesEnabled']: raise ValueError('Wrong repository or issues disabled')
    if data['visibility']!='PRIVATE': raise ValueError('This kickoff targets a private repository; get rights review/authorization before publishing to a public repository.')

def index_issues(pages,ids):
    found={}
    for page in pages:
        for issue in page:
            if 'pull_request' in issue: continue
            marks=MARK.findall(issue.get('body') or ''); t=TITLE.match(issue['title']); keys=set(marks+([t[1]] if t else []))&ids
            if len(keys)>1: raise ValueError(f'Conflicting identities in issue {issue["number"]}')
            if not keys: continue
            i=keys.pop()
            if i in found: raise ValueError(f'Duplicate task {i}: #{found[i]["number"]} and #{issue["number"]}')
            found[i]=issue
    return found

def fetch(repo):
    pages=json.loads(run('gh','api','--paginate','--slurp',f'repos/{repo}/issues?state=all&per_page=100'))
    return index_issues(pages,{r['task_id'] for r in rows()})

def publish(repo):
    validate();verify_repo(repo);found=fetch(repo)
    for r in rows():
        i=r['task_id']
        if i in found: print(f'{i}: existing #{found[i]["number"]} ({found[i]["state"]})');continue
        # Reconcile before each create to reduce races and make resume idempotent for a single writer.
        found=fetch(repo)
        if i in found: print(f'{i}: already exists');continue
        s=(DRAFT/f'{i}.md').read_text(encoding='utf-8');title,body=s.split('\n',1)
        url=run('gh','issue','create','--repo',repo,'--title',title[2:],'--body',body.strip()).strip()
        print(f'{i}: {url}',flush=True)
    status(repo)

def status(repo):
    verify_repo(repo); found=fetch(repo)
    for r in rows():
        i=r['task_id']; x=found.get(i); print(i,x['state'] if x else 'missing',x['html_url'] if x else '',sep='\t')
    print(f'Mapped {len(found)}/145',file=sys.stderr)

def check_inputs(path):
    for name,expected in json.loads((PLAN/'Audit_Manifest.json').read_text())['inputs'].items():
        p=Path(path)/name; actual=hashlib.sha256(p.read_bytes()).hexdigest()
        if actual!=expected: raise ValueError(f'Hash mismatch: {name}')
        print(f'OK {name} {actual}')

def main():
    p=argparse.ArgumentParser(description=__doc__); sub=p.add_subparsers(dest='command',required=True)
    for cmd in ('prepare','validate'):sub.add_parser(cmd)
    for cmd in ('status','publish'):sub.add_parser(cmd).add_argument('--repo',required=True)
    sub.add_parser('check-inputs').add_argument('path')
    sub.add_parser('verify-source')
    sub.add_parser('import-source').add_argument('path')
    a=p.parse_args()
    try:
        if a.command=='prepare':prepare()
        elif a.command=='validate':validate()
        elif a.command=='check-inputs':check_inputs(a.path)
        elif a.command=='verify-source':
            from cna_source_import import verify_source_tree
            print(verify_source_tree(ROOT))
        elif a.command=='import-source':
            from cna_source_import import import_source
            print(import_source(a.path,ROOT))
        elif a.command=='status':status(a.repo)
        elif a.command=='publish':publish(a.repo)
    except (ValueError,RuntimeError,OSError,AssertionError) as e:print(str(e),file=sys.stderr);return 1
    return 0
if __name__=='__main__':sys.exit(main())
