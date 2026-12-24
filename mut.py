import json,subprocess
for i,m in enumerate(json.load(open('mut.json'))):
    p=m['file'];s=open(p).read()
    if s.count(m['old'])<1: print('MUT',i,'NOT APPLIED',m['name'],flush=True);continue
    open(p,'w').write(s.replace(m['old'],m['new'],1))
    r=subprocess.run(m['test'],shell=True,capture_output=True,text=True);o=r.stdout+r.stderr
    bad=[l.split()[1] for l in o.split('\n') if l.startswith('test ') and l.endswith('FAILED')]
    w='BUILD ERROR' if 'could not compile' in o else 'KILLED' if r.returncode else 'SURVIVED'
    print('MUT',i,w,m['name'],'|',' '.join(b.split('::')[-1] for b in bad[:3]),flush=True)
    if w=='BUILD ERROR': print('\n'.join([l for l in o.split('\n') if l.startswith('error')][:3]),flush=True)
    open(p,'w').write(s)
print('RESULT mut 0',flush=True)
