// Ordinary signed demo artifact; the generic Rust CLI owns preparation and supervision.
import { readFileSync,writeFileSync,mkdirSync,existsSync,unlinkSync } from "node:fs";
import { open } from "node:fs/promises";
import { join,delimiter } from "node:path";
const mode=process.argv[2];
if(!["demo-service","demo-action","--carry","--support"].includes(mode))throw Error("Expected the fixed prepared worker protocol");
process.argv[1]="/fastgentic-prepared/library-entry-disabled.mjs";
let launch;
if(mode==="demo-service" || mode==="demo-action"){
 launch=JSON.parse(readFileSync(process.argv[3],"utf8"));if(launch.schema_version!==1)throw Error("Unsupported launch descriptor");
 process.env.FASTGENTIC_RELEASE_LIB=join(launch.assets,"libexec/fastgentic");
 process.env.FASTGENTIC_QUALIFICATION_MANIFEST=join(launch.assets,"runtime.json");
 process.env.FASTGENTIC_EXAMPLE_ASSETS=join(launch.assets,"reference-assets");
 const config=mode==="demo-service"?JSON.parse(readFileSync(launch.config,"utf8")):{};
 const ports={...launch.ports};for(const [from,to]of Object.entries(config.endpoint_aliases??{})){if(!Number.isInteger(ports[to]))throw Error("Missing declared endpoint binding");ports[from]=ports[to];}
 process.env.FASTGENTIC_DEMO_PORTS=JSON.stringify(ports);
 process.env.PATH=join(launch.assets,"bin")+delimiter+"/usr/bin:/bin";
}
process.env.FASTGENTIC_DEMO_OWNED_PROCESS_GROUP="1";process.umask(0o077);
const controller=new AbortController();for(const signal of ["SIGINT","SIGTERM"])process.once(signal,()=>controller.abort());
const {setNativeCancellation,write}=await import("../../travel/runtime.mjs");setNativeCancellation(controller.signal);
if(mode==="--carry"){
 const {carry}=await import("../transport-worker.mjs");await carry(...process.argv.slice(3));
}else if(mode==="--support"){
 const {collectReviewSupport}=await import("../../conveyancing/portal/collect-review-support.mjs");await collectReviewSupport(...process.argv.slice(3));
}else if(mode==="demo-action"){
 const root=join(launch.session,"workspace"),input=launch.input;
 if(launch.action==="lawyer-request"){
  const {pinVisitorRequest}=await import("../../conveyancing/portal/firm-dossier.mjs");
  write(launch.output,await pinVisitorRequest(root,input.role,input.revision));
 }else if(["import-instruction","import-legal-authority"].includes(launch.action)){
  if(!input || !["buyer","seller"].includes(input.role) || Buffer.byteLength(JSON.stringify(input))>2048)throw Error("Invalid bounded signed handoff");
  mkdirSync(join(root,"instructions"),{recursive:true,mode:0o700});const legal=launch.action==="import-legal-authority";
  const destination=join(root,"instructions",input.role+(legal?"-exchange-authority.json":"-instruction.json"));write(destination,input);
  if(legal){const {relayAuthority}=await import("../../conveyancing/portal/authority-relay.mjs");await relayAuthority(root,input.role);}
  else{const {relayInstruction}=await import("../../conveyancing/portal/instruction-relay.mjs");await relayInstruction(root,input.role);}
  write(launch.output,{status:"signed-handoff-retained-for-verification",file:destination,approval:"Inspect the signed application receipt; importing a file does not grant authority."});
 }else throw Error("Unknown prepared demo action");
}else{
 const config=JSON.parse(readFileSync(launch.config,"utf8"));if(config.kind!=="conveyancing-website")throw Error("Unsupported domain service");
 const root=join(launch.session,"workspace");mkdirSync(join(root,"instructions"),{recursive:true,mode:0o700});
 const {services}=await import("../../services.mjs");const procs=services();
 const {workspaces,startWorkbench}=await import("../../conveyancing/portal/visitor.mjs");
 const {pendingDeliveries,watchTransport}=await import("../transport.mjs");const {watchHandoffs}=await import("../../conveyancing/portal/enquiry-relay.mjs");
 const {serveExplorer}=await import("../../explorer/adapter.mjs");
 let workbench,explorer,journal;
 try{
  workbench=await startWorkbench(workspaces.map(({folder,app,label})=>({work:join(root,folder),app,label,port:folder==="sale"?launch.ports[launch.service]:launch.ports[folder]})),join(root,"web"),procs);
  const sources=JSON.parse(readFileSync(join(root,"inspection/sources.json"),"utf8"));
  const directory=join(launch.session,"credentials/explorer");mkdirSync(directory,{recursive:true,mode:0o700});const token=join(directory,"operator");if(existsSync(token))unlinkSync(token);
  journal=await open(join(root,"operator-actions.jsonl"),"a",0o600);
  explorer=await serveExplorer({sources,web:join(root,"inspection/web"),tokenFile:token,port:launch.ports.explorer,protocolFile:join(root,"protocol-events.jsonl"),controls:workbench.gateways.map(g=>({id:workspaces.find(w=>w.label===g.label).folder,label:g.label,restart:g.restart})),audit:async e=>{await journal.write(JSON.stringify(e)+"\n");await journal.sync();}});
  for(const {folder}of workspaces){const dest=join(launch.session,"credentials",folder);mkdirSync(dest,{recursive:true,mode:0o700});for(const role of (await import("node:fs")).readdirSync(join(root,folder,"credentials"))){if(role.endsWith(".pk8"))continue;writeFileSync(join(dest,role),readFileSync(join(root,folder,"credentials",role)),{mode:0o600});}}
  pendingDeliveries(root);
  write(launch.ready_file,{ready:true,port:launch.ports[launch.service],operator_url:explorer.url,native_gateway_count:workbench.gateways.length});
  const stopped=new Promise(resolve=>controller.signal.addEventListener("abort",resolve,{once:true}));
  const transport=watchTransport(root,controller.signal,{compiledWorker:true}).finally(()=>controller.abort());const handoffs=watchHandoffs(root,controller.signal);
  try{await Promise.race([stopped,...workbench.gateways.map(g=>g.exited.then(()=>{throw Error("Owned native gateway exited");}))]);}finally{controller.abort();await Promise.allSettled([transport,handoffs]);}
 }finally{controller.abort();await explorer?.close();await workbench?.close();await procs.close();await journal?.close();}
}
