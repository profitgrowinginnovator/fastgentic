// Private requests share the launcher's existing child process. Never retry
// a lost response against another process or another deployment.
import { resolve } from "node:path";
import { once } from "node:events";
import { createInterface } from "node:readline";

const owners = new Map();

export function attachDeliveries(directory, bindings, child) {
  const key = resolve(directory);
  const lines = createInterface({ input: child.stdout, crlfDelay: Infinity });
  let busy = false;
  let closed = false;
  const close = () => {
    closed = true;
    lines.close();
    child.stdin.destroy();
  };
  child.stdin.on("error", close);
  child.once("exit", close);
  owners.set(key, async (actor, route, input, sequence, receipt = false) => {
    const binding = Object.keys(bindings).find(name =>
      bindings[name][0] === actor && bindings[name][1] === route);
    if (!binding || busy || closed) throw Error("Private receiver unavailable");
    busy = true;
    const controller = new AbortController();
    try {
      const signal = AbortSignal.any([controller.signal, AbortSignal.timeout(125000)]);
      const response = Promise.race([
        once(lines, "line", { signal }),
        once(lines, "close", { signal }).then(() => { throw Error("Receiver stopped"); }),
      ]);
      child.stdin.write(JSON.stringify({ binding, input, sequence, receipt }) + "\n");
      const [line] = await response;
      const result = JSON.parse(line);
      if (!result.completed) return Promise.reject(Error("Delivery incomplete"));
      return result.output;
    } catch (error) {
      close();
      throw error;
    } finally {
      controller.abort();
      busy = false;
    }
  });
  return () => {
    close();
    owners.delete(key);
  };
}

export function deliveryOwner(directory) {
  return owners.get(resolve(directory));
}
