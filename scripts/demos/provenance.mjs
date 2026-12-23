// Shared publisher input identity. Documentation-only commits may reuse public
// artifacts; changed code, manifests, dependencies or build tooling cannot.
import {execFileSync} from "node:child_process";
import {createHash} from "node:crypto";
import {fileURLToPath} from "node:url";
export function sourceInputs(){
 const cwd=fileURLToPath(new URL("../../",import.meta.url));
 const paths=[".cargo",".gitattributes",".gitmodules",".gitignore","LICENSE","Cargo.toml","Cargo.lock","rust-toolchain.toml","src","crates","components","wit","examples","sdk","scripts","spikes","deployment","docs/prototypes/pc17/firm-review/access.json","docs/prototypes/pc17/firm-review/workers.json","docs/prototypes/pc17/firm-review/overlay.json","docs/prototypes/pc15/onboarding.json","docs/prototypes/pc15/invoice.json","docs/prototypes/pc15/review.json","docs/prototypes/pc15/workspace.json",".github/workflows"];
 const tree=execFileSync("git",["ls-tree","-rz","HEAD","--",...paths],{cwd,maxBuffer:16*1024*1024});
 return createHash("sha256").update(tree).digest("hex");
}
