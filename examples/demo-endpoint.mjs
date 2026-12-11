// Prepared native services bind endpoint identities once from their private launch descriptor.
export function preparedPort(original) {
  const raw = process.env.FASTGENTIC_DEMO_PORTS;
  if (!raw) return original;
  const value = JSON.parse(raw)["p" + original];
  if (!Number.isInteger(value) || value < 1 || value > 65535)
    throw Error("Prepared demo endpoint was not allocated: " + original);
  return value;
}
export function preparedAddress(original) {
  const [host, port] = original.split(":");
  if (host !== "127.0.0.1" || !/^[0-9]+$/.test(port ?? ""))
    throw Error("Expected a bounded loopback endpoint");
  return host + ":" + preparedPort(Number(port));
}
