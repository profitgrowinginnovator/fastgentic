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
 // A response includes several bounded native host calls (up to 220 seconds
 // each). Observe the one instruction before applying the shorter DOM budget.
 // Never resubmit a timed-out instruction: its effects may already have run.
 async function instruction(event,path,button){
  const started=Date.now();
  const pending=page.waitForResponse(r=>new URL(r.url()).pathname===path&&r.request().method()==="POST",{timeout:600000});
  const [response]=await Promise.all([pending,page.getByRole("button",{name:button,exact:true}).click()]);
  const data=await response.json();
  console.log(JSON.stringify({event,http_status:response.status(),duration_ms:Date.now()-started,status:data.execution?.status??null,subscription:data.execution?.subscription??null,decision:data.case?.status??null,effect_states:(data.effects??[]).slice(0,32).map(e=>({target:e.target,state:e.state}))}));
  return {response,data};
 }
 async function approve(){
  const {response,data}=await instruction("travel-manager-response","/api/respond","approve");
  assert.equal(response.status(),200,"the one manager instruction was rejected; do not retry an uncertain effect");
  assert.equal(data.execution?.status,"completed","manager response did not complete the signed workflow");
  await page.getByText("completed",{exact:true}).waitFor();
 }
 if(phase!=="resume"){
  // Opening executes multiple signed host operations. Observe their one real
  // response instead of spending a locator timeout hiding an earlier rejection.
  const {response,data}=await instruction("travel-case-opened","/api/open","Open a disruption case");
  assert.equal(response.status(),200,"the one case-opening instruction was rejected; do not retry an uncertain effect");
  assert.equal(data.execution?.status,"waiting","case opening did not reach a participant decision");
  assert.equal(data.execution?.subscription,"traveller_decision","normal travel fixture must offer the traveller a choice");
  const choice=await instruction("travel-choice-response","/api/respond","flight-1930");
  assert.equal(choice.response.status(),200,"the one traveller instruction was rejected; do not retry an uncertain effect");
  assert.equal(choice.data.execution?.status,"waiting","traveller response did not reach a participant decision");
  assert.equal(choice.data.execution?.subscription,"manager_decision","the selected flight requires manager approval");
  await page.getByText("manager_decision",{exact:true}).waitFor();
  if(phase==="pause"){
   const state=await page.request.get(`http://127.0.0.1:${launch.ports.website}/api/case`).then(r=>r.json());
   writeFileSync(join(session,"browser-before-restart.json"),JSON.stringify({task:state.task,case_id:state.case.case_id,revision:state.execution.revision}));
   console.log(JSON.stringify({passed:true,phase:"awaiting-manager-before-restart",task:state.task,case_id:state.case.case_id}));
  }else{
   const denied=await instruction("travel-unapproved-response","/api/respond","approve");
   assert.equal(denied.response.status(),409,"the traveller must not approve the manager task");
   await page.getByRole("status").filter({hasText:"could not complete"}).waitFor();
   await page.getByLabel("Synthetic identity",{exact:true}).selectOption("manager");
   await approve();
   await page.screenshot({path:join(session,"travel-native-completed.png"),fullPage:true});
   console.log(JSON.stringify({passed:true,phase:"completed",traveller_cannot_approve:true,manager_approval:true,model:"real pinned all-minilm embeddings",supplier:"simulated MCP; persisted native SQLite booking",screenshot:join(session,"travel-native-completed.png")}));
  }
 }else{
  await page.getByText("manager_decision",{exact:true}).waitFor();
  const before=JSON.parse(readFileSync(join(session,"browser-before-restart.json")));
  const state=await page.request.get(`http://127.0.0.1:${launch.ports.website}/api/case`).then(r=>r.json());assert.equal(state.task,before.task);assert.equal(state.case.case_id,before.case_id);
  await page.getByLabel("Synthetic identity",{exact:true}).selectOption("manager");await approve();
  console.log(JSON.stringify({passed:true,phase:"resumed-and-completed",same_task:state.task,same_case:state.case.case_id}));
 }
}finally{await browser.close();}
