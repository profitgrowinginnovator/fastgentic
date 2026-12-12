// Publisher build tooling. Generate the existing bounded signed read-only profiles.
import {mkdirSync,writeFileSync} from "node:fs";
import {join,resolve} from "node:path";
import {workspaces} from "../../examples/house-buying/portal/visitor.mjs";
import {prepareObserver,inspectionDeployment} from "../../examples/explorer/prepare.mjs";
import {buildExplorer} from "../../examples/explorer/build.mjs";
import {assets} from "../../examples/travel/runtime.mjs";
const root=resolve(process.argv[2]??"");if(!process.argv[2])throw Error("Supply a fresh private source workspace");
const destination=join(root,"inspection");mkdirSync(destination,{mode:0o700});const sources=[];
for(const {folder,app,label}of workspaces){const source=join(root,folder,app);if(!inspectionDeployment(source).execution_store)continue;sources.push({id:folder,label,...await prepareObserver(source,join(destination,folder),join(assets,"pr-20/observer/infrastructure.wasm"))});}
await buildExplorer(join(destination,"web"));writeFileSync(join(destination,"sources.json"),JSON.stringify(sources),{mode:0o600});
console.log(JSON.stringify({sources:sources.length,read_only:true,output:destination}));
