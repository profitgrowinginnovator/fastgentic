// Browser qualification of the real native centre, signed worker and synthetic MCP suppliers.
import assert from "node:assert/strict";
import { readFileSync,writeFileSync } from "node:fs";
import { join,resolve } from "node:path";
import { createRequire } from "node:module";
const sdk=createRequire(new URL("../../sdk/package.json",import.meta.url));const {chromium}=sdk("playwright");
const session=resolve(process.argv[2]),phase=process.argv[3]??"complete";
const launch=JSON.parse(readFileSync(join(session,"website-launch.json")));
const browser=await chromium.launch({headless:true});
try{
 const page=await browser.newPage();page.setDefaultTimeout(180000);await page.goto(`http://127.0.0.1:${launch.ports.website}`);
 if(phase!=="resume"){
  // Opening executes multiple signed host operations. Observe their one real
  // response instead of spending a locator timeout hiding an earlier rejection.
  const started=Date.now();
  const opened=page.waitForResponse(r=>new URL(r.url()).pathname==="/api/open"&&r.request().method()==="POST",{timeout:300000});
  await page.getByRole("button",{name:"Open a disruption case",exact:true}).click();
  const response=await opened,data=await response.json();
  console.log(JSON.stringify({event:"travel-case-opened",http_status:response.status(),duration_ms:Date.now()-started,status:data.execution?.status??null,subscription:data.execution?.subscription??null,decision:data.case?.status??null,effect_states:(data.effects??[]).slice(0,32).map(e=>({target:e.target,state:e.state}))}));
  assert.equal(response.status(),200,"the one case-opening instruction was rejected; do not retry an uncertain effect");
  assert.equal(data.execution?.status,"waiting","case opening did not reach a participant decision");
  assert.equal(data.execution?.subscription,"traveller_decision","normal travel fixture must offer the traveller a choice");
  await page.getByRole("button",{name:"flight-1930",exact:true}).click();
  await page.getByText("manager_decision",{exact:true}).waitFor();
  if(phase==="pause"){
   const state=await page.request.get(`http://127.0.0.1:${launch.ports.website}/api/case`).then(r=>r.json());
   writeFileSync(join(session,"browser-before-restart.json"),JSON.stringify({task:state.task,case_id:state.case.case_id,revision:state.execution.revision}));
   console.log(JSON.stringify({passed:true,phase:"awaiting-manager-before-restart",task:state.task,case_id:state.case.case_id}));
  }else{
   await page.getByRole("button",{name:"approve",exact:true}).click();
   await page.getByRole("status").filter({hasText:"could not complete"}).waitFor();
   await page.getByLabel("Synthetic identity",{exact:true}).selectOption("manager");
   await page.getByRole("button",{name:"approve",exact:true}).click();
   await page.getByText("completed",{exact:true}).waitFor();
   await page.screenshot({path:join(session,"travel-native-completed.png"),fullPage:true});
   console.log(JSON.stringify({passed:true,phase:"completed",traveller_cannot_approve:true,manager_approval:true,model:"real pinned all-minilm embeddings",supplier:"simulated MCP; persisted native SQLite booking",screenshot:join(session,"travel-native-completed.png")}));
  }
 }else{
  await page.getByText("manager_decision",{exact:true}).waitFor();
  const before=JSON.parse(readFileSync(join(session,"browser-before-restart.json")));
  const state=await page.request.get(`http://127.0.0.1:${launch.ports.website}/api/case`).then(r=>r.json());assert.equal(state.task,before.task);assert.equal(state.case.case_id,before.case_id);
  await page.getByLabel("Synthetic identity",{exact:true}).selectOption("manager");await page.getByRole("button",{name:"approve",exact:true}).click();await page.getByText("completed",{exact:true}).waitFor();
  console.log(JSON.stringify({passed:true,phase:"resumed-and-completed",same_task:state.task,same_case:state.case.case_id}));
 }
}finally{await browser.close();}
