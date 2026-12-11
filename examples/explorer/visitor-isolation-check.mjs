// Separate authenticated gateways for two isolated stores with the same logical tenant/role.
import assert from "node:assert/strict";
import { resolve, join } from "node:path";
import { readFileSync } from "node:fs";
import { once } from "node:events";
import { services } from "../services.mjs";
import { write } from "../travel/runtime.mjs";
const roots = process.argv.slice(2).map((path) => resolve(path));
assert.equal(roots.length, 2);
assert.notEqual(roots[0], roots[1]);
const owned = services(),
  gateways = [];
const post = (url, path, token, body = {}) =>
  fetch(url + path, {
    method: "POST",
    headers: {
      authorization: "Bearer " + token,
      "content-type": "application/json",
    },
    body: JSON.stringify(body),
    signal: AbortSignal.timeout(10000),
  });
try {
  for (const root of roots) {
    const work = join(root, "invoice");
    write(join(work, "profile.json"), {
      actor: "worker",
      workspace_deployment: "deployment.json",
      public: { "invoice.validate": ["validate", "invoice.validate@1"] },
      components: ["ExecutionDetail@1"],
    });
    const tokenFile = join(work, "isolation.token");
    const child = await owned.launch(
      "fastgentic",
      [
        "sdk",
        "serve",
        work,
        "--port",
        "0",
        "--web-assets",
        join(root, "web"),
        "--token-file",
        tokenFile,
      ],
      { stdio: ["ignore", "pipe", "inherit"] },
      "SIGINT",
    );
    const [bytes] = await once(child.stdout, "data", {
      signal: AbortSignal.timeout(30000),
    });
    const url = bytes.toString().trim();
    assert.match(url, /^http:\/\/127\.0\.0\.1:\d+$/);
    const seed = readFileSync(tokenFile, "utf8");
    const auth = await post(url, "/local-access-token", seed);
    assert.equal(auth.status, 200);
    gateways.push({ url, seed, token: (await auth.json()).access_token });
  }
  for (let i = 0; i < 2; i++) {
    const a = gateways[i],
      b = gateways[1 - i];
    assert.equal((await post(a.url, "/whoami", a.token)).status, 200);
    assert.equal(
      (await post(b.url, "/local-access-token", a.seed)).status,
      401,
    );
    assert.equal((await post(b.url, "/whoami", a.token)).status, 401);
    assert.equal(
      (
        await post(b.url, "/invoke/invoice.validate", a.token, {
          input: { approved: true },
        })
      ).status,
      401,
    );
    assert.equal(
      (
        await post(a.url, "/local-access-token", a.seed, {
          actor: "forged-admin",
          tenant: "foreign",
        })
      ).status,
      400,
    );
    assert.equal(
      (
        await post(
          a.url,
          "/whoami",
          a.token +
            "." +
            Buffer.from(
              JSON.stringify({ actor: "forged-admin", tenant: "foreign" }),
            ).toString("base64url"),
        )
      ).status,
      401,
    );
  }
  console.log(
    JSON.stringify({
      result: "passed",
      isolated_visitors: 2,
      same_logical_tenant_and_actor: true,
      foreign_seed_denied: true,
      foreign_session_denied: true,
      foreign_invocation_denied: true,
      forged_claims_denied: true,
      business_invocations: 0,
    }),
  );
} finally {
  await owned.close();
}
