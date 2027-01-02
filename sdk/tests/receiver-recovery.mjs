// Synthetic invoice vectors or an installed synthetic sale. Loopback only.
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import {
  existsSync,
  readFileSync,
  writeFileSync,
  mkdtempSync,
  mkdirSync,
  realpathSync,
  rmSync,
} from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
const [cli, compiler, guests] = process.argv.slice(2).map((p) => resolve(p));
assert(
  guests,
  "Supply CLI, compiler and directory with protocol adapter and SQLite guests",
);
const sale = process.argv[5];
const root = mkdtempSync(join(realpathSync(tmpdir()), "fg-recovery-"));
const source = join(root, "vectors"),
  session = join(root, "session");
const receiver = join(session, "workspace", "receiver");
const ready = join(session, "receiver.ready");
function fixture(script, ...args) {
  execFileSync(process.execPath, ["sdk/tests/" + script, ...args], {
    timeout: 300000,
    stdio: "inherit",
  });
}
try {
  const lease = createServer();
  lease.listen(0, "127.0.0.1");
  await once(lease, "listening");
  const address = "127.0.0.1:" + lease.address().port;
  lease.close();
  await once(lease, "close");
  mkdirSync(join(session, "workspace"), { recursive: true, mode: 0o700 });
  const transport = [];
  let assignments = join(source, "assignments.json");
  if (sale) {
    const { generateKeyPairSync, randomBytes, createHash } =
      await import("node:crypto");
    assignments = join(sale, "workspace/project/public-signers.json");
    const entries = JSON.parse(readFileSync(assignments));
    assert.deepEqual(
      entries.map((a) => a.subject.resource),
      ["CASE-01", "CASE-01"],
    );
    const { privateKey, publicKey } = generateKeyPairSync("ed25519");
    const token = randomBytes(32).toString("hex");
    mkdirSync(source, { mode: 0o700 });
    const binding = join(source, "binding.json");
    const save = (path, data) =>
      writeFileSync(path, JSON.stringify(data), { flag: "wx", mode: 0o600 });
    save(join(source, "client.json"), {
      listen: address,
      token,
      key: privateKey.export({ type: "pkcs8", format: "pem" }),
    });
    save(binding, {
      endpoint: address,
      signer: Buffer.from(
        publicKey.export({ format: "jwk" }).x,
        "base64url",
      ).toString("hex"),
      tokenHash: createHash("sha256").update(token).digest("hex"),
    });
    transport.push(binding);
  } else fixture("invoice-receiver-fixture.mjs", source);
  fixture("house-receiver-fixture.cjs", "--enrol", receiver);
  fixture(
    "house-receiver-fixture.cjs",
    assignments,
    receiver,
    cli,
    compiler,
    guests,
    address,
    "--supervised",
    ...transport,
  );
  if (sale) {
    assert.ok(!existsSync(join(receiver, "client.json")));
    assert.notEqual(
      readFileSync(join(receiver, "receiver-key"), "utf8").trim(),
      readFileSync(
        join(sale, "workspace/project/dispatch/receiver-key"),
        "utf8",
      ).trim(),
    );
  }
  for (const phase of ["discard", "restart"]) {
    rmSync(ready, { force: true });
    const proc = spawn(cli, ["demo-service", join(root, "launch.json")], {
      stdio: "inherit",
    });
    const stopped = once(proc, "exit");
    try {
      const deadline = Date.now() + 450000;
      while (!existsSync(ready)) {
        assert(
          proc.exitCode === null && !proc.signalCode && Date.now() < deadline,
          "receiver startup failed",
        );
        await delay(200);
      }
      fixture(
        "house-supervised-receiver.mjs",
        source,
        root,
        phase,
        ...(sale ? [sale] : []),
      );
    } finally {
      const guard = setTimeout(() => proc.kill("SIGKILL"), 30000);
      proc.kill("SIGINT");
      const [status] = await stopped;
      clearTimeout(guard);
      assert.equal(status, 0);
    }
  }
} finally {
  rmSync(root, { recursive: true, force: true });
}
