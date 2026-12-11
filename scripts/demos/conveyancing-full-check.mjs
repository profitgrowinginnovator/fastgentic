// Optional source browser automation, continuing the same native-factory case.
// The owner pauses only its website service before invoking this driver; the
// original factory, model service, WASM, profiles, keys and durable stores remain.
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {join,dirname} from "node:path";
import {execFileSync} from "node:child_process";
import {createHash} from "node:crypto";
import {fileURLToPath} from "node:url";
const launch=JSON.parse(readFileSync(process.argv[2])),workspace=join(launch.session,"workspace");
const recovery=process.argv[3]??"--resume-reviewed";
if(!["--resume-reviewed","--resume-negotiation"].includes(recovery))throw Error("Unsupported qualification recovery phase");
const root=fileURLToPath(new URL("../../",import.meta.url));
process.env.FASTGENTIC_RELEASE_LIB=join(launch.assets,"libexec/fastgentic");
process.env.FASTGENTIC_QUALIFICATION_MANIFEST=join(launch.assets,"runtime.json");
process.env.FASTGENTIC_DEMO_PORTS=JSON.stringify({...launch.ports,p49328:launch.ports.p49273});
process.env.PATH=join(launch.assets,"bin")+":"+process.env.PATH;
const sha=path=>createHash("sha256").update(readFileSync(path)).digest("hex");
const before=sha(join(workspace,"web/app.js"));
const {bundleVisitor}=await import("../../examples/conveyancing/portal/workbench.mjs");
await bundleVisitor(workspace);
assert.equal(sha(join(workspace,"web/app.js")),before,"Qualification must not change the prepared frontend");
execFileSync(process.execPath,[join(root,"examples/federation/visitor-check.mjs"),workspace,join(launch.assets,"bin"),recovery],{stdio:"inherit",timeout:3600000});
console.log(JSON.stringify({passed:true,qualification:"complete original browser scenario continued from native-factory review",same_prepared_frontend_sha256:before,source_automation:true,manual_runtime_requires_node:false}));
