const fs = require("fs"),
  c = require("crypto"),
  cp = require("child_process"),
  path = require("path");
const [publicFile, dir, cli, compiler, guests, listen] = process.argv.slice(2);
const put = (p, d) =>
  fs.writeFileSync(dir + "/" + p, d, { mode: 0o600, flag: "wx" });
const save = (p, d) => put(p, JSON.stringify(d));
if (publicFile === "--enrol") {
  for (const folder of ["", "/identity", "/inbox"])
    fs.mkdirSync(dir + folder, { mode: 0o700 });

  const key = c
    .generateKeyPairSync("ed25519")
    .privateKey.export({ format: "jwk" });
  put("identity/seed", Buffer.from(key.d, "base64url"));
  put("receiver-key", Buffer.from(key.x, "base64url").toString("hex"));
  process.exit(0);
}
const list = JSON.parse(fs.readFileSync(publicFile)),
  tenant = list[0].recipient;
const expiry = list[0].expires_ms;
if (
  !Number.isSafeInteger(expiry) ||
  expiry <= Date.now() ||
  expiry > Date.now() + 3600000 ||
  !list.every(
    (a) =>
      a.expires_ms === expiry &&
      a.recipient === tenant &&
      a.peer === list[0].peer &&
      a.subject.resource === list[0].subject.resource,
  )
)
  throw Error("Expected one current receiver enrolment");
save("identity/assignments.json", list);
put(
  "release.pem",
  c
    .generateKeyPairSync("ed25519")
    .privateKey.export({ type: "pkcs8", format: "pem" }),
);
const packaged = process.env.FASTGENTIC_TEST_PACKAGED_GUESTS === "1";
const component = packaged
  ? path.join(guests, "attestation.wasm")
  : process.cwd() +
    "/components/providers/attestation/target/wasm32-wasip3/release/fastgentic-attestation-provider.wasm";
const grants = ["fs:identity", "fs:inbox", "receive:revision"];
save("lock.json", {
  composed: c
    .createHash("sha256")
    .update(fs.readFileSync(component))
    .digest("hex"),
});
save("bindings.json", {
  identities: {
    sender: {
      tenant,
      actor: list[0].peer,
      scopes: ["invoke:receive", ...grants],
    },
  },
  routes: {
    receive: {
      capability: "receive",
      contract: "local.receive@1",
      max_grants: grants,
      files: ["identity", "inbox"].map((n) => ({
        scope: "fs:" + n,
        path: dir + "/" + n,
        guest_path: "/" + n,
        read_only: n === "identity",
      })),
    },
  },
});
cp.execFileSync(
  cli,
  [
    "package-profile",
    "--component",
    component,
    "--lock",
    "lock.json",
    "--bindings",
    "bindings.json",
    "--signing-key",
    dir + "/release.pem",
    "--key-id",
    "receiver",
    "--tenant",
    tenant,
    "--expiry-ms",
    String(expiry),
    "--output",
    "signed",
  ],
  { cwd: dir },
);
const cfg = require(dir + "/signed/deployment.json");
const r = cfg.routes.receive;
for (const name of ["component", "release"])
  r[name] = path.join(dir, "signed", r[name]);

// Isolated synthetic A2A qualification only. The transport signer is distinct
// from the two business signers and the receiver. No production material.
if (!/^127\.0\.0\.1:\d{4,5}$/.test(listen)) throw Error("Loopback only");
const supervised = process.argv[8] === "--supervised";
const transportFile = process.argv[supervised ? 9 : 8];
if (supervised) {
  if (
    !path.isAbsolute(dir) ||
    path.basename(dir) !== "receiver" ||
    path.basename(path.dirname(dir)) !== "workspace"
  )
    throw Error("Expected private workspace/receiver");
  fs.mkdirSync(path.join(dir, "listener"), { mode: 0o700 });
}
const sha = (x) => c.createHash("sha256").update(x).digest("hex");
let signer, tokenHash;
if (transportFile) {
  const binding = JSON.parse(fs.readFileSync(transportFile));
  if (
    binding.endpoint !== listen ||
    ![binding.signer, binding.tokenHash].every((x) => /^[0-9a-f]{64}$/.test(x))
  )
    throw Error("Invalid public transport enrolment");
  ({ signer, tokenHash } = binding);
} else {
  const transport = c.generateKeyPairSync("ed25519");
  const token = c.randomBytes(32).toString("hex");
  save("client.json", {
    listen,
    token,
    key: transport.privateKey.export({ format: "pem", type: "pkcs8" }),
  });

  signer = Buffer.from(
    transport.publicKey.export({ format: "jwk" }).x,
    "base64url",
  ).toString("hex");
  tokenHash = sha(token);
}
save("listen.json", { listen });
const wire = [
  ...(supervised ? ["protocol:supervise"] : []),
  "tcp:listen:" + listen,
  "http:token-sha256:" + tokenHash,
  "delegate:receive",
  "invoke:receive",
  "a2a:signer:" + signer,
  ...grants,
];
cfg.identities.sender.scopes = ["invoke:a2a", ...wire];
save("protocol.json", {
  schema_version: "1",
  profile: "local",
  adapters: ["a2a@1"],
  providers: {},
  bindings: {
    a2a: {
      target: "receive",
      contract: "local.receive@1",
      message_id_field: "task",
      structured: {
        signed: true,
        peer: list[0].peer,
        schema: "artifact.delivery@1",
        resource: list[0].subject.resource,
        resource_field: "resource",
      },
    },
  },
});
const run = (cmd, args) => cp.execFileSync(cmd, args, { timeout: 180000 });
run(compiler, ["embed-definition", dir + "/protocol.json", dir + "/data.wat"]);
const lib = path.dirname(compiler);
run(
  packaged
    ? path.join(lib, "tools/wasm-tools-1.264.0-aarch64-macos/wasm-tools")
    : "wasm-tools",
  ["parse", dir + "/data.wat", "-o", dir + "/data.wasm"],
);
run(packaged ? path.join(lib, "tools/wac/bin/wac") : "wac", [
  "compose",
  packaged ? path.join(lib, "local.wac") : "examples/infrastructure/local.wac",
  "--dep",
  "fastgentic:data=" + dir + "/data.wasm",
  "--dep",
  "fastgentic:local=" +
    guests +
    (packaged ? "/local.wasm" : "/local-infrastructure.wasm"),
  "--dep",
  "fastgentic:sqlite=" +
    guests +
    (packaged ? "/sqlite.wasm" : "/sqlite-provider.wasm"),
  "-o",
  dir + "/protocol.wasm",
]);
save("a2a-lock.json", {
  composed: sha(fs.readFileSync(dir + "/protocol.wasm")),
});
save("adapter.json", {
  identities: cfg.identities,
  routes: {
    a2a: {
      capability: "a2a",
      contract: "adapter.a2a@1",
      max_grants: wire,
      files: [],
    },
  },
});
run(cli, [
  "package-profile",
  "--component",
  dir + "/protocol.wasm",
  "--lock",
  dir + "/a2a-lock.json",
  "--bindings",
  dir + "/adapter.json",
  "--signing-key",
  dir + "/release.pem",
  "--key-id",
  "receiver",
  "--tenant",
  tenant,
  "--expiry-ms",
  String(expiry),
  "--output",
  dir + "/protocol",
]);
const adapter = require(dir + "/protocol/deployment.json").routes.a2a;
for (const name of ["component", "release"])
  adapter[name] = path.join(dir, "protocol", adapter[name]);
cfg.routes.a2a = adapter;

// File-backed nested calls require a journal on the receiving side.
fs.mkdirSync(dir + "/state", { mode: 0o700 });
const storeGrants = ["execution-store.manage", "fs:state"];
cfg.identities.store = {
  actor: "store",
  tenant,
  scopes: ["invoke:state", ...storeGrants],
};
const sqlite = guests + (packaged ? "/sqlite.wasm" : "/sqlite-provider.wasm");
save("store-lock.json", { composed: sha(fs.readFileSync(sqlite)) });
save("store.json", {
  identities: cfg.identities,
  routes: {
    state: {
      capability: "execution-store",
      contract: "local.execution-store@1",
      max_grants: storeGrants,
      files: [
        {
          scope: "fs:state",
          path: dir + "/state",
          guest_path: "/data",
          read_only: false,
        },
      ],
    },
  },
});
run(cli, [
  "package-profile",
  "--component",
  sqlite,
  "--lock",
  dir + "/store-lock.json",
  "--bindings",
  dir + "/store.json",
  "--signing-key",
  dir + "/release.pem",
  "--key-id",
  "receiver",
  "--tenant",
  tenant,
  "--expiry-ms",
  String(expiry),
  "--output",
  dir + "/store",
]);
const state = require(dir + "/store/deployment.json").routes.state;
for (const name of ["component", "release"])
  state[name] = path.join(dir, "store", state[name]);
cfg.routes.state = state;
cfg.execution_store = {
  route: "state",
  identity: "store",
  policy_ref: "local",
  contract: "local.execution-store@1",
};
cfg.execution_limits = {
  deadline_ms: 60000,
  fuel: 200000000,
  dispatch_depth: 8,
};
save("deployment.json", cfg);

if (supervised) {
  const session = path.dirname(path.dirname(dir));
  const assets = path.dirname(session);
  const config = path.join(assets, "service.json");
  const savePrivate = (file, value) =>
    fs.writeFileSync(file, JSON.stringify(value), { flag: "wx", mode: 0o600 });
  savePrivate(config, {
    kind: "protocol-receiver",
    profile: "receiver",
    identity: "sender",
    route: "a2a",
    contract: "adapter.a2a@1",
  });
  savePrivate(path.join(assets, "launch.json"), {
    schema_version: 1,
    assets,
    session,
    config,
    runtime: path.resolve(cli),
    service: "receiver",
    ports: { receiver: Number(listen.split(":")[1]) },
    ready_file: path.join(session, "receiver.ready"),
  });
}
