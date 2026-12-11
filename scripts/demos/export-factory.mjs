// Build-time only. Convert a newly provisioned synthetic workspace into public templates.
// The output contains no original credentials/private keys and no running/completed case state.
import { readFileSync, readdirSync, lstatSync, mkdirSync, writeFileSync, mkdtempSync, rmSync, copyFileSync } from "node:fs";
import { createPrivateKey, createPublicKey, createHash, verify } from "node:crypto";
import { join, resolve, relative, dirname } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { execFileSync } from "node:child_process";
import { tmpdir } from "node:os";
import { assets, release, root } from "../../examples/travel/runtime.mjs";
const [inputPath,outputPath,initializationPath,bindingsPath]=process.argv.slice(2);
const endpointAliases=bindingsPath?JSON.parse(readFileSync(bindingsPath)):{};
const initialization=initializationPath?JSON.parse(readFileSync(initializationPath)):{};
if(!outputPath)throw Error("Usage: node scripts/demos/export-factory.mjs FRESH_PRIVATE_SOURCE NEW_OUTPUT");
const input=resolve(inputPath),output=resolve(outputPath);
mkdirSync(output,{mode:0o700});mkdirSync(join(output,"templates"));
const sha=(bytes)=>createHash("sha256").update(bytes).digest("hex");
const files=[],directories=[];
function visit(dir){for(const e of readdirSync(dir,{withFileTypes:true}).sort((a,b)=>a.name.localeCompare(b.name))){
 const path=join(dir,e.name),name=relative(input,path).replaceAll("\\","/");
 if(e.isSymbolicLink())throw Error("Workspace contains symlink "+name);
 if(e.isDirectory()){directories.push(name);visit(path);}else if(e.isFile())files.push({path,name,bytes:readFileSync(path)});else throw Error("Unsupported workspace entry "+name);
}}
visit(input);
const replacements=new Map([[input,"{{session}}"]]);
const keys=[],secrets=[],privatePaths=new Set(),keyByPublic=new Map(),secretByValue=new Map();
for(const file of files){
 if(file.name.endsWith(".pk8") || file.bytes.toString("utf8").trimStart().startsWith("-----BEGIN PRIVATE KEY-----")){
  const key=file.name.endsWith(".pk8")?createPrivateKey({key:file.bytes,type:"pkcs8",format:"der"}):createPrivateKey(file.bytes);
  if(key.asymmetricKeyType!=="ed25519")throw Error("Unsupported workspace private key type");
  const pub=createPublicKey(key),der=pub.export({type:"spki",format:"der"}),pem=pub.export({type:"spki",format:"pem"}).toString();
  const publicHex=der.subarray(-32).toString("hex");let descriptor=keyByPublic.get(publicHex);
  if(!descriptor){descriptor={id:`key-${keys.length}`,outputs:[]};keys.push(descriptor);keyByPublic.set(publicHex,descriptor);replacements.set(publicHex,`{{key:${descriptor.id}:public-hex}}`);replacements.set(pem,`{{key:${descriptor.id}:public-pem}}`);}
  descriptor.outputs.push({path:file.name,format:file.name.endsWith(".pk8")?"pkcs8-der":"pkcs8-pem"});privatePaths.add(file.name);
 }
}
function secret(value){if(!/^[a-f0-9]{64}$/.test(value))throw Error("Unexpected private credential format");let id=secretByValue.get(value);if(!id){id=`secret-${secrets.length}`;secrets.push(id);secretByValue.set(value,id);replacements.set(value,`{{secret:${id}}}`);replacements.set(sha(value),`{{sha256:${id}}}`);replacements.set(sha("Bearer "+value),`{{bearer-sha256:${id}}}`);}return id;}
function findSecrets(value){if(Array.isArray(value))value.forEach(findSecrets);else if(value && typeof value==="object")for(const [key,v]of Object.entries(value)){if(["token","bearer"].includes(key)&&typeof v==="string")secret(v);else findSecrets(v);}}
for(const file of files){if(file.name.split("/").includes("credentials") && !privatePaths.has(file.name))secret(file.bytes.toString("utf8").trim());if(file.name.endsWith(".json"))findSecrets(JSON.parse(file.bytes));}
const compositions=new Map(),applications=new Map(),scannedComponents=new Set();
for(const file of files.filter(f=>f.name.endsWith(".json"))){const value=JSON.parse(file.bytes);for(const route of Object.values(value.routes??{})){
 if(!route || route.infrastructure!==true || typeof route.component!=="string" || !value.trust_roots)continue;
 const original=resolve(dirname(file.path),route.component),digest=sha(readFileSync(original));if(scannedComponents.has(digest))continue;scannedComponents.add(digest);
 const scratch=mkdtempSync(join(tmpdir(),"fastgentic-demo-definition-"));
 try{
  const trust=join(scratch,"trust.json"),definition=join(scratch,"definition.json");writeFileSync(trust,JSON.stringify(value.trust_roots),{mode:0o600});
  execFileSync("fastgentic",["export",original,"--release",resolve(dirname(file.path),route.release),"--trust",trust,"-o",definition],{timeout:120000,stdio:["ignore","ignore","inherit"]});
  const canonical=JSON.parse(readFileSync(definition));
  // package-profile uses an infrastructure filename for both group kinds. Classify
  // the verified exported definition, not that intermediate filename/flag.
  if(canonical.application_id){applications.set(digest,{definition:canonical,outputs:files.filter(f=>f.name.endsWith(".wasm") && sha(f.bytes)===digest).map(f=>f.name)});continue;}
  if(!canonical.providers || !Array.isArray(canonical.adapters))throw Error("Unrecognised infrastructure definition");
  compositions.set(digest,{definition:canonical,outputs:files.filter(f=>f.name.endsWith(".wasm") && sha(f.bytes)===digest).map(f=>f.name)});
 }finally{rmSync(scratch,{recursive:true,force:true});}
}}
const ports=new Set();
function renderString(value){for(const [from,to]of replacements)value=value.replaceAll(from,to);return value.replaceAll(/127\.0\.0\.1:([0-9]{1,5})/g,(_,port)=>{if(Number(port)<1||Number(port)>65535)throw Error("Invalid loopback endpoint");const binding=endpointAliases[`p${port}`]??`p${port}`;if(!/^p[0-9]{1,5}$/.test(binding))throw Error("Invalid declarative endpoint binding");ports.add(binding);return `127.0.0.1:{{port:${binding}}}`;});}
function render(value,key=""){
 if(typeof value==="string"){if(key==="sha256" && (compositions.has(value)||applications.has(value)))return `{{component:${value}}}`;return renderString(value);}
 if(typeof value==="number" && ["valid_until_unix_ms"].includes(key))return "{{expires_unix_ms}}";
 if(Array.isArray(value))return value.map(v=>render(v));
 if(value && typeof value==="object")return Object.fromEntries(Object.entries(value).map(([k,v])=>[renderString(k),render(v,k)]));return value;
}
const recipe={schema_version:1,validity_seconds:14400,keys,secrets,directories:directories.filter(n=>!/(?:^|\/)(?:registry|node_modules)(?:\/|$)/.test(n)),files:[],signatures:[],compositions:[],applications:[],inspections:[]};
mkdirSync(join(output,"providers"));
for(const name of ["local.wasm","sqlite.wasm"])copyFileSync(join(assets,"demo-providers",name),join(output,"providers",name));
const lib=join(output,"libexec/fastgentic");mkdirSync(join(lib,"tools/wac/bin"),{recursive:true});mkdirSync(join(lib,"tools/wasm-tools-1.264.0-aarch64-macos"));
for(const name of ["fastgentic-host","fastgentic-compiler","local.wac","tools/wac/bin/wac","tools/wasm-tools-1.264.0-aarch64-macos/wasm-tools"])copyFileSync(join(release(),name),join(lib,name));
for(const [digest,composition]of compositions){const source=`templates/compose-${recipe.compositions.length}.json`;writeFileSync(join(output,source),JSON.stringify(render(composition.definition)));recipe.compositions.push({id:digest,outputs:composition.outputs,definition:source,local:"providers/local.wasm",sqlite:"providers/sqlite.wasm"});}
// Only application definitions with session-bound endpoints/keys need rebuilding.
// Select an original registry by its independently verified dependency digests.
const registryFiles=[...files];
// External build registries are only candidates: original signed dependency
// manifest/component hashes below must match before any guest can be included.
for(const directory of [join(release(),"registry"),join(assets,"pr-07/registry"),join(assets,"pr-12/registry")]){
 let entries;try{entries=readdirSync(directory,{withFileTypes:true});}catch(error){if(error.code==="ENOENT")continue;throw error;}
 for(const entry of entries){if(!entry.isFile() || !/\.(?:wasm|json)$/.test(entry.name))continue;const path=join(directory,entry.name);registryFiles.push({name:path,path,bytes:readFileSync(path)});}
}
const registries=new Map();
for(const file of registryFiles.filter(f=>f.name.endsWith(".extension.json"))){const directory=dirname(file.name);if(!registries.has(directory))registries.set(directory,new Map());const manifest=JSON.parse(file.bytes);registries.get(directory).set(manifest.id,{file,manifest});}
for(const [digest,application]of [...applications]){
 const original=application.definition;
 if(JSON.stringify(render(original))===JSON.stringify(original)){applications.delete(digest);continue;}
 const dependencies=Object.entries(original.dependencies??{}).filter(([id])=>id!=="$router");
 const match=[...registries].find(([,entries])=>dependencies.length && dependencies.every(([id,pin])=>{const item=entries.get(id);return item && sha(item.file.bytes)===pin.manifest_sha256 && item.manifest.runtime.sha256===pin.component_sha256;}));
 if(!match)throw Error("No digest-matching source registry for session-bound application "+original.application_id);
 const definition=structuredClone(original);delete definition.dependencies;
 const source=`templates/application-${recipe.applications.length}.json`;writeFileSync(join(output,source),JSON.stringify(render(definition)));
 const directory=match[0],registry=[];
 for(const file of registryFiles.filter(f=>dirname(f.name)===directory && (f.name.endsWith(".wasm") || f.name.endsWith(".extension.json") || f.name.endsWith("/router.json")))){
  const json=file.name.endsWith(".json"),path=`templates/registry-${recipe.applications.length}-${registry.length}.${json?"json":"wasm"}`;
  writeFileSync(join(output,path),json?JSON.stringify(render(JSON.parse(file.bytes))):file.bytes);
  registry.push({path:relative(directory,file.name),source:path,format:json?"json":"bytes"});
 }
 recipe.applications.push({id:digest,outputs:application.outputs,definition:source,registry});
}
for(const file of files.filter(f=>f.name.endsWith("/artifact.json"))){
 const metadata=JSON.parse(file.bytes),application=applications.get(metadata.application_digest);if(!application)continue;
 const release=files.find(f=>{if(!f.name.endsWith(".release.json"))return false;const value=JSON.parse(f.bytes);return value.manifest && JSON.parse(value.manifest).sha256===metadata.application_digest;});
 if(!release)throw Error("Missing signed release for session-bound inspector application");
 const directory=dirname(file.name);
 recipe.inspections.push({component:application.outputs[0],release:release.name,trust:directory+"/application-trust.json",definition:directory+"/canonical.json",metadata:file.name});
}
let total=0;
for(const file of files){
 if(file.name.endsWith(".wasm") && (compositions.has(sha(file.bytes))||applications.has(sha(file.bytes))))continue;
 if(privatePaths.has(file.name) || /(?:^|\/)(?:registry|node_modules)(?:\/|$)/.test(file.name) || /\.(?:mjs|wat|wac)$/.test(file.name) || file.name.endsWith(".gitignore") || file.name.endsWith("principal-digests.json") || file.name.includes("owner.sqlite") || file.name.endsWith("lock.json") || file.name.endsWith(".routes.json"))continue;
 if(file.name.endsWith("executions.sqlite") || file.name.endsWith("executions.sqlite-journal")){
  const db=new DatabaseSync(file.path,{readOnly:true});try{
   const rows=db.prepare("SELECT json_extract(record,'$.route') AS route,json_extract(record,'$.status') AS status FROM executions").all();
   const allowed=initialization[file.name]??[];
   if(rows.some(r=>r.status!=="completed" || !allowed.includes(r.route)))throw Error("Do not export case/approval executions: "+file.name);
   if(rows.length)console.log(JSON.stringify({excluded_seed_executions:rows.length,store:file.name,routes:[...new Set(rows.map(r=>r.route))]}));
  }finally{db.close();}continue;
 }
 let format="bytes",data=file.bytes;
 if(file.name.endsWith("canonical.json") && files.some(f=>f.name===file.name.replace(/canonical\.json$/,"artifact.json") && JSON.parse(f.bytes).definition_sha256===sha(file.bytes))){format="bytes";}
 else if(file.name.endsWith(".json")){
  format="json";let value=JSON.parse(file.bytes);
  if(value.manifest && value.signature){
   const manifest=JSON.parse(value.manifest);
   const publicHex=[...keyByPublic.keys()].find(hex=>{
    const publicKey=createPublicKey({key:Buffer.concat([Buffer.from("302a300506032b6570032100","hex"),Buffer.from(hex,"hex")]),type:"spki",format:"der"});
    return verify(null,Buffer.from(value.manifest),publicKey,Buffer.from(value.signature,"hex"));
   });
   if(!publicHex)throw Error("Cannot verify/regenerate original WASM signer: "+file.name);
   recipe.signatures.push({path:file.name,key:keyByPublic.get(publicHex).id});value={...value,signature:"session-generated",manifest};
  }
  data=Buffer.from(JSON.stringify(render(value)));
 }else if(file.name.split("/").includes("credentials") || file.name.endsWith(".pub") || file.name.endsWith(".pem") || file.name.endsWith(".html")){
  format="text";data=Buffer.from(renderString(file.bytes.toString("utf8")));
 }
 for(const privateFile of files.filter(f=>privatePaths.has(f.name))){if(data.includes(privateFile.bytes))throw Error("Private signing key embedded in public artifact "+file.name);}
 for(const value of secretByValue.keys()){if(data.includes(Buffer.from(value)))throw Error("Private credential embedded in public artifact "+file.name);}
 const source=`templates/${String(recipe.files.length).padStart(5,"0")}.${format==="json"?"json":format==="text"?"txt":"bin"}`;
 writeFileSync(join(output,source),data);recipe.files.push({path:file.name,source,format});total+=data.length;
}
// Principal credential hashes are derived from newly generated secrets, not published values.
for(const file of files.filter(f=>f.name.endsWith("principal-digests.json"))){const source=`templates/${String(recipe.files.length).padStart(5,"0")}.json`;writeFileSync(join(output,source),JSON.stringify(render(JSON.parse(file.bytes))));recipe.files.push({path:file.name,source,format:"json"});}
writeFileSync(join(output,"factory.json"),JSON.stringify(recipe));
writeFileSync(join(output,"private-ports.json"),JSON.stringify([...ports].sort()));
console.log(JSON.stringify({output,public_templates:recipe.files.length,generated_keys:keys.length,generated_secrets:secrets.length,signatures:recipe.signatures.length,private_ports:ports.size,bytes:total}));
