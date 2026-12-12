// Shared publisher input identity. Documentation-only commits may reuse public
// artifacts; changed code, manifests, dependencies or build tooling cannot.
import {execFileSync} from "node:child_process";
import {createHash} from "node:crypto";
import {fileURLToPath} from "node:url";
export function sourceInputs(){
 const cwd=fileURLToPath(new URL("../../",import.meta.url));
 const paths=[".cargo",".gitattributes",".gitmodules",".gitignore","LICENSE","Cargo.toml","Cargo.lock","rust-toolchain.toml","src","crates","components","wit","examples","sdk","scripts","spikes","deployment",".github/workflows/publish-main.yml"];
 const tree=execFileSync("git",["ls-tree","-rz","HEAD","--",...paths],{cwd,maxBuffer:16*1024*1024});
 return createHash("sha256").update(tree).digest("hex");
}
