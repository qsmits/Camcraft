import subprocess,sys,re
A='crates/app/src/'
M=[
('N1 a refusal in no folder is ignored',A+'operation/member.rs','    let (first, found) = run_one(*alone)?;','    let Ok((first, found)) = run_one(*alone) else { return run_one(job) };'),
('N2 a held path in no folder is ignored',A+'operation/member.rs','    if held(&first, &found) {','    if false && held(&first, &found) {'),
('N3 the holding note does not count',A+'operation/member.rs','found.iter().any(Warning::blocks_post) || path.notes','found.iter().any(Warning::blocks_post) || false && path.notes'),
('N4 made once for all members',A+'rest/alone.rs','    if Placing::of(world, name).is_none() {\n        return true;\n    }\n    let Ok(Credited','    if true || Placing::of(world, name).is_none() {\n        return true;\n    }\n    let Ok(Credited'),
('N5 the first place is left out when copy 1 is off',A+'rest/copies.rs','        if first_off { own.insert(0, (1, [0.0; 3])) }','        if false && first_off { own.insert(0, (1, [0.0; 3])) }'),
('N6 the first place sees the other copies too',A+'rest/copies.rs','        if near(*c, [0.0; 3]) {\n','        if false && near(*c, [0.0; 3]) {\n'),
('N7 a tilted operation ahead is dropped',A+'rest/copies.rs',' || stock_sim::first_posed(&a.moves).is_some());',');'),
('N8 a cut of a folder with copy 1 off counts',A+'rest/ahead.rs','let (cut, sig, moves) = if credit.is_none() || off.contains(n) {','let (cut, sig, moves) = if credit.is_none() || off.contains(n) && super::copies::Placing::of(world, name).is_none() {'),
('N9 only the first place is asked for a hole',A+'rest/pilots.rs','one.into_iter().chain(self.copies.iter().map(|c| &c[..]))','one.into_iter().chain(self.copies.iter().take(1).map(|c| &c[..]))'),
('N10 the first place has the holes of other copies',A+'rest/pilots.rs','    let first = c == [0.0; 3];','    let first = false;'),
('N11 the live check reads the copies only',A+'operation/first_traverse_member.rs','    let mut first = crate::rest::as_alone(read);','    let mut first = read();'),
('N12 the skin of a dropped operation is lost',A+'operation/generate.rs','.max(leave_ahead);','.max(0.0 * leave_ahead);'),
('N13 the zero shift is not read',A+'operation/rapid_stack.rs','        out.push([0.0; 3]);\n','        if false { out.push([0.0; 3]) }\n'),
('N14 an uncut shape that was cut is a proof',A+'operation/rapid_stack.rs','true_shape && !self.cut_before &&','true_shape &&'),
('N15 the places ahead are not in the stamp',A+'rest/copies.rs','            if !p.with(a) {\n                put(','            if p.lacks(a, &t).is_some() {\n                put('),
('N16 the cell comes from what counts only',A+'rest/alone.rs','    if Placing::of(world, name).is_none() {\n        return tool_r;','    if true || Placing::of(world, name).is_none() {\n        return tool_r;'),
]
T=[['--lib','rest::alone'],['--test','files_n_to_p','pattern_ahead'],['--test','drill_prior','low_hop_carried'],['--test','files_r','a_skin_beside_the_first']]
only=sys.argv[1:] 
for name,f,a,b in M:
    s=open(f).read()
    if s.count(a)!=1: print('MUT',name,'| NO PATTERN',s.count(a),flush=True); continue
    open(f,'w').write(s.replace(a,b)); red=[]; bad=None; ran=0
    for t in T:
        r=subprocess.run(['cargo','test','--locked','--no-fail-fast','-p','camcraft-app',*t],capture_output=True,text=True)
        o=r.stdout+r.stderr
        if re.search(r'^error(\[|: could not compile)',o,re.M): bad=re.search(r'^error.*',o,re.M).group(0)[:120]; break
        ran+=sum(int(x) for x in re.findall(r'(\d+) passed',o))
        red+=re.findall(r'^test (\S+) \.\.\. FAILED',o,re.M)
    open(f,'w').write(s)
    print('MUT',name,'|','NO BUILD '+bad if bad else ('RED %d: '%len(red)+', '.join(x.split('::')[-1] for x in red[:4]) if red else 'SURVIVES'),'| green',ran,flush=True)
print('ALL EXIT')
