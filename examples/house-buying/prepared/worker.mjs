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
 const {collectReviewSupport}=await import("../../house-buying/portal/collect-review-support.mjs");await collectReviewSupport(...process.argv.slice(3));
}else if(mode==="demo-action"){
 const root=join(launch.session,"workspace"),input=launch.input;
 if(launch.action==="lawyer-request"){
  const {pinVisitorRequest}=await import("../../house-buying/portal/firm-dossier.mjs");
  write(launch.output,await pinVisitorRequest(root,input.role,input.revision));
 }else if(["import-instruction","import-legal-authority"].includes(launch.action)){
  if(!input || !["buyer","seller"].includes(input.role) || Buffer.byteLength(JSON.stringify(input))>2048)throw Error("Invalid bounded signed handoff");
  mkdirSync(join(root,"instructions"),{recursive:true,mode:0o700});const legal=launch.action==="import-legal-authority";
  const destination=join(root,"instructions",input.role+(legal?"-exchange-authority.json":"-instruction.json"));write(destination,input);
  if(legal){const {relayAuthority}=await import("../../house-buying/portal/authority-relay.mjs");await relayAuthority(root,input.role);}
  else{const {relayInstruction}=await import("../../house-buying/portal/instruction-relay.mjs");await relayInstruction(root,input.role);}
  write(launch.output,{status:"signed-handoff-retained-for-verification",file:destination,approval:"Inspect the signed application receipt; importing a file does not grant authority."});
 }else throw Error("Unknown prepared demo action");
}else{
 const config=JSON.parse(readFileSync(launch.config,"utf8"));
 if(config.kind==="execution-explorer"){
  const root=join(launch.session,"workspace");const {native,release}=await import("../../travel/runtime.mjs");
  const marker=join(root,"fixture-executions.json");
  if(!existsSync(marker)){
   const receipts=[];
   for(const kind of ["network","invoice"]){
    const work=join(root,kind),deployment=join(work,"deployment.json"),host=join(release(),"fastgentic-host");
    let result=await native(host,["run",deployment,"worker",kind==="network"?"lookup":"validate",kind==="network"?"dispatch.lookup@1":"invoice.validate@1",join(work,"input.json")]);
    if(kind==="network"){
     if(result.status!=="waiting" || !result.subscription?.startsWith("child:"))throw Error("Synthetic network inspection did not delegate");
     await native(host,["resume",deployment,"worker",result.subscription.slice(6)]);
     result=await native(host,["resume",deployment,"worker",result.execution]);
    }
    if(result.status!=="completed")throw Error("Synthetic inspection fixture did not complete");receipts.push({kind,execution:result.execution});
   }
   write(marker,{synthetic:true,read_only_frontend:true,receipts});
  }
  const directory=join(launch.session,"credentials",launch.service);mkdirSync(directory,{recursive:true,mode:0o700});const token=join(directory,"operator");if(existsSync(token))unlinkSync(token);
  const {serveExplorer}=await import("../../explorer/adapter.mjs");
  const explorer=await serveExplorer({sources:JSON.parse(readFileSync(join(root,"inspection/sources.json"))),web:join(root,"inspection/web"),tokenFile:token,port:launch.ports[launch.service]});
  try{write(launch.ready_file,{ready:true,port:launch.ports[launch.service]});await new Promise(resolve=>controller.signal.addEventListener("abort",resolve,{once:true}));}finally{await explorer.close();}
 }else if(config.kind==="conveyancing-website"){

 const root=join(launch.session,"workspace");mkdirSync(join(root,"instructions"),{recursive:true,mode:0o700});
 const {services}=await import("../../services.mjs");const procs=services();
 const {workspaces,startWorkbench}=await import("../../house-buying/portal/visitor.mjs");
 const {pendingDeliveries,watchTransport}=await import("../transport.mjs");const {watchHandoffs}=await import("../../house-buying/portal/enquiry-relay.mjs");
 const {serveExplorer}=await import("../../explorer/adapter.mjs");
 let workbench,explorer,journal;
 try{
  workbench=await startWorkbench(workspaces.map(({folder,app,label})=>({work:join(root,folder),app,label,port:folder==="sale"?launch.ports[launch.service]:launch.ports[folder]})),join(root,"web"),procs,[{label:"Operator inspector",url:`http://127.0.0.1:${launch.ports.explorer}`}]);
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
 }else throw Error("Unsupported domain service");
}
