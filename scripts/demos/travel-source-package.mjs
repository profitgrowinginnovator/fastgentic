import {execFileSync} from "node:child_process";
import {join} from "node:path";
import {root} from "../../examples/travel/runtime.mjs";
const [source,output,cli,worker]=process.argv.slice(2);
if(!worker)throw Error("Supply NEW_SOURCE NEW_OUTPUT CLI TRAVEL_WORKER");
for(const [script,args]of [["travel-source.mjs",[source]],["travel.mjs",[source,output,cli,worker]]])execFileSync(process.execPath,[join(root,"scripts/demos",script),...args],{stdio:"inherit",timeout:1800000});
