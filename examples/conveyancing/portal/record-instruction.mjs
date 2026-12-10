import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { onboard } from "../coordinator/instruction.mjs";
const [dir, file] = process.argv.slice(2);
if (!dir || !file)
  throw Error(
    "Usage: node record-instruction.mjs COORDINATOR_DIR SIGNED_INSTRUCTION.json",
  );
const data = readFileSync(file);
if (data.length > 2048) throw Error("Oversized client instruction");
console.log(await onboard(resolve(dir), JSON.parse(data)));
