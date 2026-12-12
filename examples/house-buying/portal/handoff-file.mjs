import { openSync, closeSync, readSync, fstatSync, constants } from "node:fs";
export function readHandoff(path) {
  let file;
  try {
    file = openSync(
      path,
      constants.O_RDONLY | constants.O_NOFOLLOW | constants.O_NONBLOCK,
    );
  } catch (e) {
    if (e.code === "ENOENT") return;
    throw e;
  }
  try {
    const stat = fstatSync(file);
    if (!stat.isFile() || stat.size < 2 || stat.size > 2048)
      throw Error("Invalid instruction file");
    const buffer = Buffer.alloc(2049);
    const length = readSync(file, buffer, 0, buffer.length, 0);
    if (length !== stat.size) throw Error("Incomplete instruction");
    return JSON.parse(buffer.subarray(0, length).toString("utf8"));
  } finally {
    closeSync(file);
  }
}
