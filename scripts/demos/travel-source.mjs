// Build-time source provisioning. The published runner and services are native Rust.
import { cpSync, existsSync } from "node:fs";
import { join, resolve } from "node:path";
import { openSession, assets } from "../../examples/travel/runtime.mjs";
const directory=process.argv[2];
if(!directory)throw Error("Usage: node scripts/demos/travel-source.mjs FRESH_PRIVATE_DIRECTORY");
const source=resolve(directory);
if(existsSync(source))throw Error("Choose a fresh private travel source directory; existing cases are never changed");
const session=await openSession(source,"centre");await session.close();
// Keep the original build registry beside the source workspace. The generic
// exporter admits only manifests/runtime bytes matching its signed dependencies.
cpSync(join(assets,"pr-15/registry"),join(source,"build/registry"),{recursive:true});
console.log(JSON.stringify({prepared:directory,case_created:false,services_started:false,original_registry:"build/registry"}));
