"""Produce a single-file, no-server preview from the same HTML/CSS/JS and JSON sources."""
from pathlib import Path
import json
p=Path(__file__).resolve().parents[1]
files={str(f.relative_to(p)):json.loads(f.read_text()) for d in ('json-render','scenarios','system-of-record','synthetic-documents') for f in (p/d).rglob('*.json')}
docs={f.stem:f.read_text() for f in (p/'synthetic-documents').glob('*.md')}
# Encode as JS literals, neutralizing HTML script closing tags in fixture text.
jsliteral=lambda x:json.dumps(x,ensure_ascii=False).replace('<','\\u003c')
state=(p/'frontend/src/state.mjs').read_text().replace('export const ','const ').replace('export function ','function ')
app=(p/'frontend/src/app.js').read_text().replace("import {createState,ready,derive,apply} from './state.mjs';",'')
app=app.replace("const root='../'; const get=async path=>{const r=await fetch(root+path);if(!r.ok)throw Error(path+' unavailable');return r.json()};",f'const fixtureData={jsliteral(files)}; const fixtureDocs={jsliteral(docs)}; const get=async path=>structuredClone(fixtureData[path]);')
app=app.replace("const r=await fetch(root+'synthetic-documents/'+id+'.md');if(!r.ok)throw Error('Could not load document');$('doc-title').textContent=d.title;$('doc-content').textContent=await r.text();", "$('doc-title').textContent=d.title;$('doc-content').textContent=fixtureDocs[id];")
assert 'fetch(' not in app and 'import {' not in app
# Keep the module's top-level await; local file persistence can be browser-dependent.
app=app.replace("function sync(){localStorage.setItem(key,JSON.stringify(state));}","function sync(){try{localStorage.setItem(key,JSON.stringify(state));}catch{ /* file-origin storage is browser-dependent */ }}")
html=(p/'frontend/index.html').read_text().replace('<link rel="stylesheet" href="styles/main.css">','<style>'+ (p/'frontend/styles/main.css').read_text()+'</style>').replace('<script type="module" src="src/app.js"></script>','<script type="module">\n'+state+'\n'+app+'\n</script>')
(p/'frontend/standalone.html').write_text(html)
