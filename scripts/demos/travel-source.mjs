// Build-time source provisioning. The published runner and services are native Rust.
import { openSession } from "../../examples/travel/runtime.mjs";
const directory=process.argv[2];
if(!directory)throw Error("Usage: node scripts/demos/travel-source.mjs FRESH_PRIVATE_DIRECTORY");
const session=await openSession(directory,"centre");await session.close();
console.log(JSON.stringify({prepared:directory,case_created:false,services_started:false}));
