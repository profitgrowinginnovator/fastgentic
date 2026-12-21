// Syntax only. The caller must still verify the signed record and its owner.
export function isExecutionId(value) {
  return typeof value === "string" &&
    /^(?:(?:local|resident)-[0-9]+-[0-9]+|gateway-[a-f0-9]{64})$/.test(value);
}
