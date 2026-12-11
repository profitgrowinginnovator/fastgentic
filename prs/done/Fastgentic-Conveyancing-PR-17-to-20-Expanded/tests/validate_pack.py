from pathlib import Path
import hashlib,json
p=Path(__file__).resolve().parents[1]
files=list(p.rglob('*.json'))
for f in files: json.loads(f.read_text())
index=json.loads((p/'synthetic-documents/index.json').read_text())
for row in index:
    path=(p/'synthetic-documents'/row['path']).resolve()
    assert path.is_relative_to(p)
    assert hashlib.sha256(path.read_bytes()).hexdigest()==row['sha256'],path
workers=json.loads((p/'applications/workers.json').read_text())
assert len(workers)==13 and len({w['id'] for w in workers})==13
ops={o['id'] for o in json.loads((p/'system-of-record/operations.json').read_text())['operations']}
assert all(set(w['allowed_operations'])<=ops for w in workers)
for org in ['buyer-firm','seller-firm','estate-agent']:
    app=json.loads((p/'applications'/f'{org}.json').read_text())
    assert all(w['owner']==org for w in app['workers'])
print(f'PASS: {len(files)} JSON files parse; {len(index)} document digests verified; 13 worker references resolve.')
