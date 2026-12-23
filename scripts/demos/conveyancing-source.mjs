// Ordinary consumer build recipe. No generic CLI changes are needed.
import {execFileSync} from "node:child_process";
import {join,resolve} from "node:path";
import {prepareVisitor} from "../../examples/house-buying/portal/workbench.mjs";
import {root} from "../../examples/travel/runtime.mjs";
import {checkVisitorEntry} from "./conveyancing-entry-check.mjs";
const [source,output,cli,bun,notices]=process.argv.slice(2);
if(!notices)throw Error("Supply NEW_SOURCE NEW_OUTPUT CLI PINNED_BUN BUN_LICENSE");
await prepareVisitor(resolve(source),true);
checkVisitorEntry(join(source,"serve.mjs"));
for(const [script,args]of [["showcase-observers.mjs",[source]],["conveyancing.mjs",[source,output,cli,bun,notices]]])execFileSync(process.execPath,[join(root,"scripts/demos",script),...args],{stdio:"inherit",timeout:1800000});
