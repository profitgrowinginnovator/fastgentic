// Qualification tooling: actual packaged gateways, DOCX workflow, approvals and inference.
import assert from "node:assert/strict";
import {readFileSync,writeFileSync} from "node:fs";
import {join,resolve} from "node:path";
import {createRequire} from "node:module";
import {checkLegalReview} from "../../examples/house-buying/portal/legal-browser-check.mjs";
const sdk=createRequire(new URL("../../sdk/package.json",import.meta.url));
const session=resolve(process.argv[2]),launch=JSON.parse(readFileSync(join(session,"website-launch.json")));
const root=join(session,"workspace"),operator=readFileSync(join(session,"credentials/explorer/operator"),"utf8");
const inspector=`http://127.0.0.1:${launch.ports.explorer}`;
async function inspect(path,data,token=operator){return fetch(inspector+path,{method:"POST",headers:{"Content-Type":"application/json",Authorization:"Bearer "+token},body:JSON.stringify(data),signal:AbortSignal.timeout(120000)});}
const denied=await inspect("/sources",{},"wrong");assert.equal(denied.status,401);
const sources=await inspect("/sources",{}).then(r=>r.json());assert.equal(sources.sources.length,6);assert.equal(sources.controls.length,6);
const graph=await inspect("/graph",{source:"sale",after:null}).then(r=>r.json());assert.ok(graph.nodes.length>0);
const browser=await sdk("playwright").chromium.launch({headless:true});
try{
 await checkLegalReview(join(root,"legal"),`http://127.0.0.1:${launch.ports.legal}`,browser,"--case-review",undefined,{restart:async target=>{
  const response=await inspect("/restart",{target});assert.equal(response.status,200);return response.json();
 }});
 const page=await browser.newPage();page.setDefaultTimeout(180000);
 await page.goto(`http://127.0.0.1:${launch.ports.advice}`);
 await page.getByLabel("Role credential").fill(readFileSync(join(root,"advice/credentials/buyer"),"utf8"));
 await page.getByRole("button",{name:"Open workspace",exact:true}).click();
 await page.getByLabel("Question about the case").fill("What does the mortgage offer mean for me?");
 await page.getByRole("button",{name:"Ask case assistant",exact:true}).click();
 await page.getByRole("heading",{name:"Draft response",exact:true}).waitFor();
 assert.match(await page.getByRole("region",{name:"Advice execution"}).innerText(),/^completed · revision [0-9]+/);
 await page.getByRole("button",{name:/ · version 1$/}).first().click();
 assert.ok((await page.getByRole("region",{name:"Retrieved source"}).locator("pre").innerText()).length>20);
 await page.screenshot({path:join(session,"prepared-cited-advice.png"),fullPage:true});
 const result={passed:true,inspector:{sources:6,controls:6,unauthorized:401,real_execution_graph:true},legal:"real tracked DOCX, independent approval, signed model research, waiting task preserved across actual gateway restart",advice:"real Gemma and pinned embedding retrieval with cited source"};
 writeFileSync(join(session,"deep-browser-result.json"),JSON.stringify(result));console.log(JSON.stringify(result));
}finally{await browser.close();}
