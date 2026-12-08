import {FastgenticClient} from "@fastgentic/client";
import {readFile} from "node:fs/promises";
import assert from "node:assert/strict";
const client=new FastgenticClient({endpoint:process.env.FG_URL,allowLocalHttp:true,getAccessToken:async()=>(await readFile(process.env.FG_TOKEN_FILE,"utf8")).trim()});
if(process.argv[2]==="start"){
  const state=await client.invoke({application:"dispatch",capability:"lookup",input:{node:"edge-a"}});
  const page=await client.history(state.execution);
  assert.equal(state.status,"waiting");
  console.log(JSON.stringify({id:state.execution,child:state.subscription.slice(6),cursor:page.cursor}));
}else{
  const saved=JSON.parse(process.env.FG_BOOKMARK);
  if(process.argv[2]==="expired"){
    await assert.rejects(client.snapshot(saved.id),e=>e.status===401);
  }else{
    const state=await client.snapshot(saved.id);assert.equal(state.status,"waiting");
    assert.equal((await client.resume(saved.child)).status,"completed");
    assert.equal((await client.resume(saved.id)).status,"completed");
    const page=await client.history(saved.id,saved.cursor);
    assert.ok(!page.reset && page.events.length>0);
    assert.equal(JSON.parse(page.snapshot.output_json).engineer,"field-tech");
    console.log("Durable parent and child recovered after full server restart; old token denied and saved cursor replayed.");
  }
}
