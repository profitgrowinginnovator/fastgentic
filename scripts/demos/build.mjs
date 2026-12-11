// Publisher-only orchestration. Never used by a manual demo installation.
import {execFileSync} from "node:child_process";
import {mkdirSync,copyFileSync} from "node:fs";
import {resolve,join} from "node:path";
import {root} from "../../examples/travel/runtime.mjs";
import {prepareVisitor} from "../../examples/conveyancing/portal/workbench.mjs";
const [destination,cli,worker,bun,notices]=process.argv.slice(2);
if(!notices)throw Error("Usage: node scripts/demos/build.mjs NEW_OUTPUT CLI TRAVEL_WORKER PINNED_BUN BUN_LICENSE");
const out=resolve(destination);mkdirSync(out,{mode:0o700});
const run=(script,...args)=>execFileSync(process.execPath,[join(root,script),...args],{stdio:"inherit",timeout:1800000});
for(const variant of ["invoice-ai","conveyancing","audited-workforce","travel","parallel","advisory","federation","explorer","network","demo-runtime"])run("examples/build.mjs",variant);
run("examples/models.mjs","both");
// Full validity is bounded by the existing four-hour source-session maximum.
process.env.FASTGENTIC_DEMO_SESSION_MS="14400000";
await prepareVisitor(join(out,"showcase-source"),true);
run("scripts/demos/showcase-observers.mjs",join(out,"showcase-source"));
run("scripts/demos/conveyancing.mjs",join(out,"showcase-source"),join(out,"conveyancing"),resolve(cli),resolve(bun),resolve(notices));
run("scripts/demos/travel-source.mjs",join(out,"travel-source"));
run("scripts/demos/travel.mjs",join(out,"travel-source"),join(out,"travel"),resolve(cli),resolve(worker));
run("scripts/demos/network.mjs",join(out,"network"),resolve(cli));
for(const name of ["original.docx","reviewed.docx"]){mkdirSync(join(out,"conveyancing/samples"),{recursive:true});copyFileSync(join(root,"examples/conveyancing/buyerlegal/documents",name),join(out,"conveyancing/samples",name));}
console.log(JSON.stringify({packages:["conveyancing","travel","network"],output:out,private_source_directories:"never publish the *-source directories"}));
