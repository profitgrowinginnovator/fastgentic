// Local protocol fixture. No application UI or external identity accounts.
import { chromium } from "playwright";
import { build } from "esbuild";
import { Provider } from "oidc-provider";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { execFileSync } from "node:child_process";
import { createServer } from "node:https";
import { generateKeyPairSync, randomUUID } from "node:crypto";
import { once } from "node:events";
import assert from "node:assert/strict";
const dir = mkdtempSync(join(tmpdir(), "fg-oidc-"));
let browser, server;
try {
  execFileSync(
    "openssl",
    [
      "req",
      "-x509",
      "-newkey",
      "rsa:2048",
      "-nodes",
      "-keyout",
      "key",
      "-out",
      "cert",
      "-days",
      "1",
      "-subj",
      "/CN=127.0.0.1",
    ],
    { cwd: dir, stdio: "ignore" },
  );
  const script = (
    await build({
      entryPoints: [
        new URL("../packages/client/dist/oidc.js", import.meta.url).pathname,
      ],
      bundle: true,
      format: "iife",
      globalName: "sdk",
      write: false,
    })
  ).outputFiles[0].text;
  let handler;
  server = createServer(
    {
      key: readFileSync(join(dir, "key")),
      cert: readFileSync(join(dir, "cert")),
    },
    (req, res) => {
      if (req.url === "/test" || req.url.startsWith("/callback?")) {
        res.writeHead(200, { "Content-Type": "text/html" });
        res.end("<!doctype html><title>OIDC qualification</title>");
        return;
      }
      handler(req, res);
    },
  );
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const issuer = "https://127.0.0.1:" + server.address().port;
  const callback = issuer + "/callback";
  const key = generateKeyPairSync("rsa", {
    modulusLength: 2048,
  }).privateKey.export({ format: "jwk" });
  const provider = new Provider(issuer, {
    jwks: { keys: [{ ...key, alg: "RS256", use: "sig", kid: randomUUID() }] },
    clients: [
      {
        client_id: "sdk",
        grant_types: ["authorization_code", "refresh_token"],
        redirect_uris: [callback],
        response_types: ["code"],
        token_endpoint_auth_method: "none",
      },
    ],
    issueRefreshToken: () => true,
    features: { revocation: { enabled: true } },
    ttl: { AccessToken: 7 },
  });
  handler = provider.callback();
  browser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH,
  });
  const context = await browser.newContext({ ignoreHTTPSErrors: true });
  await context.route("**/*", (route) =>
    new URL(route.request().url()).origin === issuer
      ? route.continue()
      : route.abort(),
  );
  const owner = await context.newPage();
  await owner.goto(issuer + "/test");
  await owner.addScriptTag({ content: script });
  const login = await owner.evaluate(
    async ({ issuer, callback }) => {
      for (const value of [
        callback + "?code=bad&state=wrong",
        issuer + "/wrong?code=bad",
      ]) {
        const check = await sdk.beginLogin({
          issuer,
          callback,
          clientId: "sdk",
        });
        let denied = false;
        try {
          await check.finish(new URL(value));
        } catch {
          denied = true;
        }
        if (!denied) throw Error("Unexpected callback accepted");
      }
      window.pending = await sdk.beginLogin({
        issuer,
        callback,
        clientId: "sdk",
      });
      return pending.authorization.href;
    },
    { issuer, callback },
  );
  assert.equal(
    new URL(login).searchParams.get("code_challenge_method"),
    "S256",
  );
  const page = await context.newPage();
  page.setDefaultTimeout(10000);
  await page.goto(login);
  await page.locator("input[name=login]").fill("synthetic");
  await page.locator("input[name=password]").fill(randomUUID());
  await page.locator("button[type=submit]").click();
  await page.getByRole("button", { name: "Continue" }).click();
  await page.waitForURL(callback + "?**");
  const success = await owner.evaluate(async (url) => {
    window.session = await pending.finish(new URL(url));
    window.first = await session.getAccessToken();
    try {
      await pending.finish(new URL(url));
      return false;
    } catch {
      return true;
    }
  }, page.url());
  assert.ok(success);
  await owner.waitForTimeout(3000);
  const outcome = await owner.evaluate(async () => {
    const [a, b] = await Promise.all([
      session.getAccessToken(),
      session.getAccessToken(),
    ]);
    const revoked = await session.logout();
    let denied = false;
    try {
      await session.getAccessToken();
    } catch {
      denied = true;
    }
    return { rotated: first !== a, shared: a === b, revoked, denied };
  });
  assert.deepEqual(outcome, {
    rotated: true,
    shared: true,
    revoked: true,
    denied: true,
  });
  console.log(
    "OIDC SDK passed PKCE, callback single use, refresh, revocation and sign-out",
  );
} finally {
  await browser?.close();
  server?.closeAllConnections();
  server?.close();
  rmSync(dir, { recursive: true, force: true });
}
