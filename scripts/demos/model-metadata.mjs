// Preserve exact qualified OCI metadata when an upstream tag changes. Weights
// remain independently hash-verified downloads from the manufacturer's registry.
import {readFileSync,copyFileSync,mkdirSync} from "node:fs";
import {createHash} from "node:crypto";
import {join,dirname,resolve} from "node:path";
import {fileURLToPath} from "node:url";
export function modelMetadata(output,manifest){
 const root=fileURLToPath(new URL("../../",import.meta.url));
 const spec=JSON.parse(readFileSync(join(root,manifest)));
 for(const model of spec.models){
  if(!model.manifest)continue;
  const name=model.name.replace(":","-")+".manifest";
  const source=join(root,"examples/demo-models",name),bytes=readFileSync(source);
  if(createHash("sha256").update(bytes).digest("hex")!==model.sha256)throw Error("Qualified model metadata digest mismatch");
  const destination=resolve(output,model.manifest);
  if(!destination.startsWith(resolve(output)+"/"))throw Error("Unsafe model metadata output");
  mkdirSync(dirname(destination),{recursive:true});copyFileSync(source,destination);
  const config=JSON.parse(bytes).config,sha=config.digest.match(/^sha256:([a-f0-9]{64})$/)?.[1];
  if(!sha)throw Error("Invalid pinned model configuration digest");
  const configFile=join(root,"examples/demo-models/blobs","sha256-"+sha),data=readFileSync(configFile);
  if(createHash("sha256").update(data).digest("hex")!==sha || data.length!==config.size)throw Error("Qualified model configuration digest mismatch");
  const out=join(output,"models/blobs","sha256-"+sha);mkdirSync(dirname(out),{recursive:true});copyFileSync(configFile,out);
 }
}
