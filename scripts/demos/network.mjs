import {npmNotices} from "./notices.mjs";
// Build-time only: package the existing Network Desk and native SDK service.
import { cpSync, copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve, dirname } from "node:path";
import { createRequire } from "node:module";
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { DatabaseSync } from "node:sqlite";
import { assets, root, release } from "../../examples/travel/runtime.mjs";
const [destination, cli] = process.argv.slice(2);
if (!destination || !cli) throw Error("Usage: node scripts/demos/network.mjs NEW_OUTPUT NATIVE_CLI");
const out = resolve(destination);
mkdirSync(out, {mode:0o700});
const profileDir=join(out,"network");mkdirSync(profileDir);
const compiler=join(release(),"fastgentic-compiler");
const built=join(assets,"demo-network-onboarding");
execFileSync(compiler,["build",join(root,"examples/onboarding/application.json"),join(assets,"pr-07/registry"),built],{timeout:180000,stdio:"inherit"});
const profile=JSON.parse(readFileSync(join(root,"examples/embedded-react/release/profile.json")));
const sources=new Map([
 ["1ba1dd76c8ba85c3fc7fe90e2abea485183a2209f6ed9ca46d0fc35dd1d0ebd3",join(assets,"pr-12/dispatch/application.wasm")],
 ["21cbd992e186e07303c87c8d7b42144d4c2561cd13df9f3dcacb9638ca7808b8",join(assets,"pr-12/application/application.wasm")],
 ["92aa8b737b577bee6658e96c412bee6fd4e7f3a59e7e658b07c199a2476646cd",join(built,"application.wasm")],
 ["a85aae4392327f06a0960c8939876ee83f9c0fb47fd87aa99750fbc4b5156af2",join(assets,"pr-12/infrastructure.wasm")],
]);
mkdirSync(join(profileDir,"components"));
for (const config of Object.values(profile.profiles)) for(const route of Object.values(config.routes)) {
 const file=sources.get(route.manifest.sha256);
 if(!file) throw Error("Unmapped existing SDK component "+route.manifest.sha256);
 const bytes=readFileSync(file),sha=createHash("sha256").update(bytes).digest("hex");
 route.manifest.sha256=sha;route.component=`components/${sha}.wasm`;
 writeFileSync(join(profileDir,route.component),bytes);
}
writeFileSync(join(profileDir,"profile.json"),JSON.stringify(profile));
mkdirSync(join(profileDir,"seed/sql"),{recursive:true});mkdirSync(join(profileDir,"seed/statements"));
const db=new DatabaseSync(join(profileDir,"seed/sql/business.sqlite"));
try{db.exec(readFileSync(join(root,"examples/embedded-react/release/seed.sql"),"utf8"));}finally{db.close();}
copyFileSync(join(root,"examples/network/read_node.sql"),join(profileDir,"seed/statements/read_node.sql"));
const sdk=createRequire(new URL("../../sdk/package.json",import.meta.url));
await sdk("esbuild").build({entryPoints:[join(root,"examples/embedded-react/app.jsx")],outfile:join(profileDir,"app.js"),bundle:true,minify:true,format:"esm",nodePaths:[dirname(dirname(sdk.resolve("react/package.json")))],define:{"process.env.NODE_ENV":'"production"'}});
copyFileSync(join(root,"examples/embedded-react/index.html"),join(profileDir,"index.html"));
mkdirSync(join(out,"bin"));copyFileSync(resolve(cli),join(out,"bin/fastgentic"));
mkdirSync(join(out,"libexec/fastgentic"),{recursive:true});
copyFileSync(join(release(),"fastgentic-host"),join(out,"libexec/fastgentic/fastgentic-host"));
mkdirSync(join(out,"services"));
writeFileSync(join(out,"services/network.json"),JSON.stringify({kind:"sdk-http",profile:"network",web:"network",libexec:"libexec/fastgentic"}));
copyFileSync(join(root,"LICENSE"),join(out,"LICENSE"));
npmNotices(out);
console.log(JSON.stringify({output:out,components:sources.size,source_only_build:true,node_required_at_runtime:false}));
