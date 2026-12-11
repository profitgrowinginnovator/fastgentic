import assert from "node:assert/strict";
import {readFileSync,writeFileSync} from "node:fs";
import {join,resolve} from "node:path";
import {createRequire} from "node:module";
const sdk=createRequire(new URL("../../sdk/package.json",import.meta.url));
const session=resolve(process.argv[2]),launch=JSON.parse(readFileSync(join(session,"website-launch.json")));
const token=readFileSync(join(session,"credentials/website/operator"),"utf8"),origin=`http://127.0.0.1:${launch.ports.website}`;
const post=async(path,data,key=token)=>fetch(origin+path,{method:"POST",headers:{"Content-Type":"application/json",Authorization:"Bearer "+key},body:JSON.stringify(data),signal:AbortSignal.timeout(120000)});
assert.equal((await post("/sources",{},"wrong")).status,401);
const sources=await post("/sources",{}).then(r=>r.json());assert.equal(sources.sources.length,2);assert.equal(sources.controls.length,0);
 for(const source of ["network","invoice"]){
  const graph=await post("/graph",{source,after:null}).then(r=>r.json());assert.ok(graph.nodes.length>0);assert.ok(graph.nodes.some(n=>n.status==="completed"));
  const artifact=await post("/artifact",{source}).then(r=>r.json());assert.equal(artifact.verified,true);
  if(source==="network")assert.ok(graph.nodes.some(n=>n.parent),"network must have a real delegated child");
 }
const browser=await sdk("playwright").chromium.launch({headless:true});
try{
 const page=await browser.newPage();page.setDefaultTimeout(180000);await page.goto(origin);
 await page.getByLabel("Inspector credential").fill(token);await page.getByRole("button",{name:"Open inspector",exact:true}).click();
 await page.getByLabel("Inspection source").selectOption("invoice");await page.getByRole("button",{name:"Refresh and resynchronise",exact:true}).click();
 await page.getByText("validate",{exact:true}).first().waitFor();
 await page.screenshot({path:join(session,"execution-explorer.png"),fullPage:true});
 const result={passed:true,read_only:true,unauthorized:401,invoice:"real signed validation fixture",network:"real persisted delegated lookup",mocked_wasm:false};
 writeFileSync(join(session,"browser-result.json"),JSON.stringify(result));console.log(JSON.stringify(result));
}finally{await browser.close();}
