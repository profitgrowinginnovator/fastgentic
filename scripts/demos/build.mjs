// Publisher-only orchestration. Consumers are declared in catalog.json.
import {createHash} from "node:crypto";
import {execFileSync} from "node:child_process";
import {mkdirSync,readFileSync} from "node:fs";
import {resolve,join,dirname} from "node:path";
import {root} from "../../examples/travel/runtime.mjs";
const [destination,cli,worker,bun,notices]=process.argv.slice(2);
if(!notices)throw Error("Usage: node scripts/demos/build.mjs NEW_OUTPUT CLI TRAVEL_WORKER PINNED_BUN BUN_LICENSE");
const catalog=JSON.parse(readFileSync(new URL("./catalog.json",import.meta.url)));
if(catalog.schema_version!==1)throw Error("Unsupported publisher catalog");
const only = process.env.FASTGENTIC_ONLY_DEMO;
const demos = catalog.demos.filter(demo => !only || demo.id === only);
if (only && demos.length !== 1) throw Error("Expected one declared example");
const variants = only ? demos[0].build_variants : catalog.build_variants;
if (!variants?.length || variants.some(item => !catalog.build_variants.includes(item)))
  throw Error("Missing or unknown build input");
const out=resolve(destination);mkdirSync(out,{mode:0o700});
const privateSources=join(dirname(out),"demo-private-sources");mkdirSync(privateSources,{recursive:true,mode:0o700});
const run=(script,...args)=>execFileSync(process.execPath,[join(root,script),...args],{stdio:"inherit",timeout:1800000});
for(const variant of variants)run("examples/build.mjs",variant);
const local = demos.filter(entry => entry.id !== process.env.FASTGENTIC_RIG_DEMO);
if (local.length) run("examples/models.mjs","manifest",...local.map(entry => join(root,entry.manifest)));
const providers=join(root,"target/webchat-providers");
const builtDigest=(name)=>createHash("sha256").update(readFileSync(join(providers,name))).digest("hex");
if (variants.includes("webchat-providers")) {
  process.env.FASTGENTIC_BUILT_MODEL_SHA256=builtDigest("model.wasm");
  if (demos.some(entry => entry.builder.script === "scripts/demos/webchat.mjs" &&
    JSON.parse(readFileSync(join(root,dirname(entry.manifest),"webchat.json"))).fixture === "portfolio"))
    process.env.FASTGENTIC_BUILT_PMD_SHA256=builtDigest("pmd");
}
process.env.FASTGENTIC_DEMO_SESSION_MS="14400000";
const ids=new Set();
for(const demo of demos){
 if(!/^[a-z][a-z0-9-]{0,63}$/.test(demo.id) || ids.has(demo.id) || !/^scripts\/demos\/[a-z0-9-]+\.mjs$/.test(demo.builder.script))throw Error("Invalid publisher catalog entry");ids.add(demo.id);
 const values={"$manifest":demo.manifest,"$output":join(out,demo.id),"$source":join(privateSources,demo.id),"$cli":resolve(cli),"$worker":resolve(worker),"$bun":resolve(bun),"$bun_license":resolve(notices)};
 run(demo.builder.script,...demo.builder.arguments.map(value=>{if(!(value in values))throw Error("Unknown publisher placeholder");return values[value];}));
}
console.log(JSON.stringify({packages:[...ids],output:out,private_source_directories:privateSources}));
