// Capture a real failed signed execution without disclosing inputs or raw failure text.
import assert from 'node:assert/strict';
import {resolve,join} from 'node:path';
import {readFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {serveExplorer} from './adapter.mjs';
import {buildExplorer} from './build.mjs';
const sdk=createRequire(new URL('../../sdk/package.json',import.meta.url)),root=resolve(process.argv[2]),observer=join(root,'invoice-observer');
await buildExplorer(join(root,'web'));
const site=await serveExplorer({sources:[{id:'invoice',label:'Signed failed execution',deployment:join(observer,'deployment.json'),identity:'operator',route:'history',artifact:join(observer,'artifact.json'),definition:join(observer,'canonical.json')}],web:join(root,'web'),tokenFile:join(root,'error-operator.token')});let browser;
try{const token=readFileSync(join(root,'error-operator.token'),'utf8');const reply=await fetch(site.url+'/graph',{method:'POST',headers:{authorization:'Bearer '+token,'content-type':'application/json'},body:JSON.stringify({source:'invoice',after:null}),signal:AbortSignal.timeout(120000)});assert.equal(reply.status,200);const failed=(await reply.json()).nodes.find(node=>node.status==='failed');assert.ok(failed?.error_code);
browser=await sdk('playwright').chromium.launch({headless:true});const page=await browser.newPage();page.setDefaultTimeout(150000);const errors=[];page.on('pageerror',e=>errors.push(e.message));await page.goto(site.url);await page.getByLabel('Inspector credential').fill(token);await page.getByRole('button',{name:'Open inspector',exact:true}).click();await page.getByRole('button',{name:failed.id,exact:true}).click();await page.getByRole('heading',{name:'Effect journal',exact:true}).waitFor();const code=page.locator('dt').filter({hasText:/^Runtime error code$/}).locator('xpath=following-sibling::dd[1]');assert.equal(await code.innerText(),failed.error_code);await page.screenshot({path:join(root,'failed-execution-explorer.png'),fullPage:true});assert.deepEqual(errors,[]);console.log(JSON.stringify({result:'passed',execution:failed.id,status:'failed',safe_error_code:failed.error_code,raw_failure_text_excluded:true,page_errors:0}));}finally{await browser?.close();await site.close();}
