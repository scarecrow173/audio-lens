import json, os, glob
base='evidence/al274-mp4-c1-production-connection'
rows=[]
for p in sorted(glob.glob(base+'/regressions/*/verdict.json')):
    g=os.path.basename(os.path.dirname(p))
    try:
        d=json.load(open(p))
        c=d.get('cost_summary',{})
        rows.append((g,d.get('verdict'),c.get('verified_proofs'),c.get('selected_proofs'),c.get('total_elapsed_ms'),c.get('max_observed_rss_kb'),d.get('reason','')))
    except Exception as e: rows.append((g,'unreadable','','','','',str(e)))
with open(base+'/regression-summary.md','w') as f:
    f.write('| group | verdict | proofs | elapsed ms | max RSS KiB | reason |\n| --- | --- | --- | ---: | ---: | --- |\n')
    for r in rows:
        f.write('| {} | {} | {}/{} | {} | {} | {} |\n'.format(*[str(x).replace('|','/') for x in r]))
    f.write('\n')
print(open(base+'/regression-summary.md').read())
