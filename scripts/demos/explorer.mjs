import {npmNotices} from "./notices.mjs";
// Build-time packaging of the existing read-only invoice/network explorer frontend.
import {mkdirSync,readFileSync,writeFileSync,copyFileSync,cpSync} from "node:fs";
import {execFileSync} from "node:child_process";
import {createHash} from "node:crypto";
import {join,resolve} from "node:path";
import {prepareInspectionFixture} from "../../examples/explorer/fixture.mjs";
import {prepareObserver} from "../../examples/explorer/prepare.mjs";
import {buildExplorer} from "../../examples/explorer/build.mjs";
import {assets,root,release} from "../../examples/travel/runtime.mjs";
const [source,destination,cli,bun,notices]=process.argv.slice(2);
if(!notices)throw Error("Usage: node scripts/demos/explorer.mjs NEW_SOURCE NEW_OUTPUT CLI PINNED_BUN BUN_LICENSE");
const input=resolve(source),out=resolve(destination);mkdirSync(input,{mode:0o700});mkdirSync(join(input,"inspection"),{mode:0o700});
const sources=[];
for(const kind of ["network","invoice"]){
 const fixture=await prepareInspectionFixture(join(input,kind),kind,{execute:false});
 sources.push({id:kind,label:"Synthetic "+kind,...await prepareObserver(fixture.work,join(input,"inspection",kind),join(assets,"pr-20/observer/infrastructure.wasm"))});
}
await buildExplorer(join(input,"inspection/web"));writeFileSync(join(input,"inspection/sources.json"),JSON.stringify(sources),{mode:0o600});
execFileSync(process.execPath,[join(root,"scripts/demos/export-factory.mjs"),input,out],{stdio:"inherit",timeout:600000});
mkdirSync(join(out,"bin"));mkdirSync(join(out,"services"));copyFileSync(resolve(cli),join(out,"bin/fastgentic"));
// Same source and engine as conveyancing; verified byte identity determines cache reuse.
execFileSync(resolve(bun),["build","--compile","--trim","--no-compile-autoload-dotenv","--no-compile-autoload-bunfig","--no-compile-autoload-tsconfig","--no-compile-autoload-package-json","--disallow-code-generation-from-strings",join(root,"examples/house-buying/prepared/worker.mjs"),"--outfile",join(out,"bin/explorer-worker")],{stdio:"inherit",timeout:180000});
writeFileSync(join(out,"services/factory.json"),JSON.stringify({kind:"workspace-factory",recipe:"factory.json"}));
writeFileSync(join(out,"services/website.json"),JSON.stringify({kind:"execution-explorer"}));
cpSync(join(resolve(release(),"../.."),"notices"),join(out,"notices"),{recursive:true});
mkdirSync(join(out,"notices/bun"),{recursive:true});copyFileSync(resolve(notices),join(out,"notices/bun/LICENSE.md"));
execFileSync(resolve(bun),["build",join(root,"examples/house-buying/prepared/worker.mjs"),"--target=bun","--outfile",join(out,"notices/bun/worker.bundle.mjs")],{stdio:"inherit",timeout:180000});
const sha=path=>createHash("sha256").update(readFileSync(path)).digest("hex");
writeFileSync(join(out,"runtime.json"),JSON.stringify({schema_version:1,kind:"prepared-demo-runtime",platform:"macos-arm64",binaries:Object.fromEntries(["fastgentic-host","fastgentic-compiler"].map(n=>[n,sha(join(out,"libexec/fastgentic",n))]))}));
writeFileSync(join(out,"notices/bun/RELINK.md"),`The worker embeds Bun 1.4.5 and JavaScriptCore. See LICENSE.md for upstream notices and relinking instructions. Application source is worker.bundle.mjs. Bun source: https://github.com/oven-sh/bun/tree/bun-v1.4.5 . Follow upstream instructions to rebuild Bun with modified WebKit, then run: bun build --compile --trim --no-compile-autoload-dotenv --no-compile-autoload-bunfig --no-compile-autoload-tsconfig --no-compile-autoload-package-json --disallow-code-generation-from-strings worker.bundle.mjs --outfile explorer-worker .\n`);
copyFileSync(join(root,"LICENSE"),join(out,"LICENSE"));
npmNotices(out);
console.log(JSON.stringify({output:out,frontend:"existing read-only execution explorer",fixtures:"real signed synthetic invoice validation and delegated network lookup; no invoice approval UI"}));
