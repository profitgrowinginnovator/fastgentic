// Maintainer build-time publisher. Metadata is signed; transport is never a trust root.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { lstatSync, readdirSync, readFileSync, mkdirSync, writeFileSync, copyFileSync, mkdtempSync, rmSync } from "node:fs";
import { resolve, join, relative, dirname } from "node:path";
import { tmpdir } from "node:os";
import {sourceInputs} from "./provenance.mjs";
import { gzipSync } from "node:zlib";
const [manifestPath, artifactsPath, outputPath, keyPath, sequenceText] = process.argv.slice(2);
if(!sequenceText) throw Error("Usage: node scripts/demos/publication.mjs MANIFEST ARTIFACT_DIRECTORY NEW_OUTPUT MINISIGN_KEY SEQUENCE");
const root=resolve(new URL("../../",import.meta.url).pathname);
const commit=execFileSync("git",["rev-parse","HEAD"],{cwd:root,encoding:"utf8"}).trim();
if(!/^(?:[a-f0-9]{40}|[a-f0-9]{64})$/.test(commit)) throw Error("Expected an immutable Git commit");
const tracked=execFileSync("git",["status","--porcelain","--untracked-files=no"],{cwd:root,encoding:"utf8"}).trim();
if(tracked) throw Error("Refuse to attest artifacts from a dirty source checkout");
const manifest=relative(root,resolve(manifestPath));
if(manifest.startsWith("..") || manifest.includes("\\")) throw Error("Manifest must belong to the checked-out repository");
const sha=(bytes)=>createHash("sha256").update(bytes).digest("hex");
const manifestBytes=readFileSync(resolve(manifestPath));
const spec=JSON.parse(manifestBytes);
if(![1,2].includes(spec.schema_version) || !/^[a-z][a-z0-9-]{0,63}$/.test(spec.id)) throw Error("Invalid demo manifest");
const sequence=Number(sequenceText);
if(!Number.isSafeInteger(sequence)||sequence<1) throw Error("Positive monotonic publication sequence required");
const artifacts=resolve(artifactsPath), output=resolve(outputPath);
const provenance=JSON.parse(readFileSync(join(dirname(artifacts),"SOURCE-INPUTS.json")));
if(provenance.schema_version!==1 || provenance.source_inputs_sha256!==sourceInputs())throw Error("Public packages do not match this snapshot's source/build/dependency inputs; rebuild instead of publishing stale artifacts");
mkdirSync(output,{mode:0o700});mkdirSync(join(output,"objects"));
const inventory=[];
function collect(dir){for(const entry of readdirSync(dir,{withFileTypes:true}).sort((a,b)=>a.name.localeCompare(b.name))){
 const file=join(dir,entry.name),path=relative(artifacts,file).replaceAll("\\","/");
 if(!/^[A-Za-z0-9_./-]+$/.test(path)||path.split("/").some(p=>!p||p.startsWith("."))) throw Error("Unsafe artifact path "+path);
 const stat=lstatSync(file);
 if(stat.isSymbolicLink()) throw Error("Symlinks are forbidden in demo publications");
 if(stat.isDirectory()){collect(file);continue;}
 if(!stat.isFile()||stat.size===0||stat.size>1024*1024*1024)throw Error("Unsupported artifact size or type: "+path);
 const data=readFileSync(file);
 if(/(?:-----BEGIN (?:RSA |EC |ENCRYPTED )?PRIVATE KEY-----[\r\n]+[A-Za-z0-9+\/=\r\n]{40,}-----END (?:RSA |EC |ENCRYPTED )?PRIVATE KEY-----|MINISIGN_SECRET_KEY=[A-Za-z0-9+\/=]{40,})/.test(data.toString("utf8")) || /(?:^|\/)(?:credentials|development\.pem|.*\.pk8)(?:\/|$)/.test(path)) throw Error("Private credential material is forbidden: "+path);
 const digest=sha(data);let transport;
 if(data.length>16*1024*1024){const compressed=gzipSync(data,{level:9,mtime:0});if(compressed.length>100*1024*1024)throw Error("Compressed transport exceeds GitHub regular-file limit: "+path);const hash=sha(compressed);writeFileSync(join(output,"objects",hash),compressed);transport={encoding:"gzip",sha256:hash,bytes:compressed.length};}
 else copyFileSync(file,join(output,"objects",digest));
 inventory.push({path,sha256:digest,bytes:stat.size,executable:["cffaedfe","feedfacf","cafebabe","bebafeca","7f454c46"].includes(data.subarray(0,4).toString("hex")) || data.subarray(0,2).toString()==="MZ",...(transport?{transport}:{})});
}}
collect(artifacts);
if(inventory.length===0 || inventory.length>4096)throw Error("Invalid artifact inventory size");
const platform=spec.schema_version===2?"portable":`${process.platform==='darwin'?'macos':process.platform==='win32'?'windows':process.platform}-${process.arch==='arm64'?'aarch64':process.arch==='x64'?'x86_64':process.arch}`;
if(spec.schema_version===2 && (!inventory.some(a => "./"+a.path===spec.application.source && (spec.application.sha256==="publication" || spec.application.sha256===a.sha256)) || inventory.some(a=>a.executable)))throw Error("Invalid portable inventory");
if(spec.schema_version===1 && !spec.platforms.includes(platform))throw Error("Build platform absent from demo manifest");
const origin=execFileSync("git",["remote","get-url","origin"],{cwd:root,encoding:"utf8"}).trim();
const repository=origin.replace(/^https:\/\/github\.com\//,"").replace(/^git@github\.com:/,"").replace(/\.git$/,"");
if(!/^[A-Za-z0-9_-]+\/[A-Za-z0-9_-]+$/.test(repository))throw Error("Expected a GitHub origin repository");
const metadata=JSON.stringify({schema_version:1,repository,commit,source_inputs_sha256:provenance.source_inputs_sha256,manifest_path:manifest,manifest_sha256:sha(manifestBytes),platform,sequence,expires_unix:Math.floor(Date.now()/1000)+14*86400,artifacts:inventory});
if(Buffer.byteLength(metadata)>1024*1024 || inventory.reduce((n,a)=>n+a.bytes,0)>8*1024**3 || inventory.reduce((n,a)=>n+(a.transport?.bytes??a.bytes),0)>8*1024**3)throw Error("Publication exceeds native metadata/artifact resource budgets");
const scratch=mkdtempSync(join(tmpdir(),"fastgentic-demo-sign-"));
try{
 const message=join(scratch,"metadata.json"),signature=join(scratch,"metadata.minisig");
 writeFileSync(message,metadata,{mode:0o600});
 execFileSync("minisign",["-S","-l","-s",resolve(keyPath),"-m",message,"-x",signature],{stdio:["ignore","ignore","inherit"],timeout:60000});
 execFileSync("minisign",["-V","-p",join(root,"scripts/binstall/release.pub"),"-m",message,"-x",signature],{stdio:["ignore","ignore","inherit"],timeout:60000});
 const target=join(output,commit,spec.id);mkdirSync(target,{recursive:true});
 writeFileSync(join(target,platform+".json"),JSON.stringify({metadata,signature:readFileSync(signature,"utf8")})+"\n");
 console.log(JSON.stringify({commit,demo:spec.id,platform,artifacts:inventory.length,bytes:inventory.reduce((n,a)=>n+a.bytes,0),output}));
}finally{rmSync(scratch,{recursive:true,force:true});}
