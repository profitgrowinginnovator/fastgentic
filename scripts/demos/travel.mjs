// Build-time assembly; manual use requires only native artifacts and Ollama.
import {execFileSync} from "node:child_process";
import {copyFileSync,cpSync,mkdirSync,writeFileSync} from "node:fs";
import {join,resolve} from "node:path";
import {root,release} from "../../examples/travel/runtime.mjs";
const [source,destination,cli,worker]=process.argv.slice(2);
if(!worker)throw Error("Usage: node scripts/demos/travel.mjs FRESH_SOURCE NEW_OUTPUT CLI TRAVEL_WORKER");
const out=resolve(destination);
execFileSync(process.execPath,[join(root,"scripts/demos/export-factory.mjs"),resolve(source),out],{stdio:"inherit",timeout:600000});
mkdirSync(join(out,"bin"));mkdirSync(join(out,"services"));
copyFileSync(resolve(cli),join(out,"bin/fastgentic"));copyFileSync(resolve(worker),join(out,"bin/travel-worker"));
mkdirSync(join(out,"web"));for(const name of ["index.html","app.js","centre.css"])copyFileSync(join(root,"examples/travel/centre",name),join(out,"web",name));
copyFileSync(join(root,"examples/travel/approval/travel-fares.txt"),join(out,"travel-fares.txt"));
for(const [name,config]of Object.entries({factory:{kind:"workspace-factory",recipe:"factory.json"},models:{kind:"ollama",models:["all-minilm:22m"]},research:{kind:"supplier",role:"research"},booking:{kind:"supplier",role:"booking"},website:{kind:"centre",web:"web"}}))writeFileSync(join(out,"services",name+".json"),JSON.stringify(config));
cpSync(join(resolve(release(),"../.."),"notices"),join(out,"notices"),{recursive:true});
copyFileSync(join(root,"LICENSE"),join(out,"LICENSE"));
console.log(JSON.stringify({output:out,native:true,suppliers:"simulated",ranking:"local deterministic",retrieval:"real pinned embedding model"}));
