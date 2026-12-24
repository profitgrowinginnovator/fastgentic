// Independent clients for a synthetic, non-terminal assignment. Keep tokens in memory.
import assert from "node:assert/strict";

export async function verifyJournalRevocation(url, owner, peer, execution) {
  const base = new URL(url);
  assert.equal(base.hostname, "127.0.0.1");
  assert.equal(typeof execution, "string");
  const route = "/execution-transitions";
  const post = (path, token, body = {}) =>
    fetch(new URL(path, base), {
      method: "POST",
      redirect: "error",
      headers: {
        Authorization: "Bearer " + token,
        "Content-Type": "application/json",
        Accept: path === route ? "application/x-ndjson" : "application/json",
      },
      body: JSON.stringify(body),
      signal: AbortSignal.timeout(30000),
    });
  const login = async (invitation) => {
    const response = await post("/local-access-token", invitation);
    assert.equal(response.status, 200);
    const { access_token } = await response.json();
    assert.equal(typeof access_token, "string");
    return access_token;
  };
  const subscribe = (token) =>
    post(route, token, { execution, after: null, include_presentation: true });
  const observe = async (token) => {
    const response = await subscribe(token);
    assert.equal(response.status, 200);
    const reader = response.body
      .pipeThrough(new TextDecoderStream())
      .getReader();
    let text = "";
    while (!text.includes("\n")) {
      const frame = await reader.read();
      assert.equal(frame.done, false);
      text += frame.value;
      assert(text.length < 262144);
    }
    const { snapshot } = JSON.parse(text.split("\n")[0]);
    assert.equal(snapshot.execution, execution);
    assert.equal(snapshot.status, "waiting");
    return { reader, firstFrame: performance.now() };
  };
  const other = await login(peer);
  const denied = await subscribe(other);
  assert.equal(denied.status, 422);
  assert.deepEqual(await denied.json(), { error: "request rejected" });
  const revoked = await login(owner);
  const { reader, firstFrame } = await observe(revoked);
  assert.equal((await post("/logout", revoked)).status, 200);
  // Drain bytes already in transit. A full waiting stream has twelve frames
  // at least 400 ms apart. The queued-frame boundary is checked in Rust.
  while (!(await reader.read()).done) {
    assert(performance.now() - firstFrame < 3500, "journal did not close");
  }
  assert(performance.now() - firstFrame < 3500, "journal expired naturally");
  assert.equal((await subscribe(revoked)).status, 401);
  assert.equal((await post("/whoami", revoked)).status, 401);
  assert.equal((await post("/whoami", other)).status, 200);
  const fresh = await login(owner);
  await (await observe(fresh)).reader.cancel();
  for (const token of [fresh, other])
    assert.equal((await post("/logout", token)).status, 200);
  console.log("Private journal isolated, revoked during delivery and reopened");
}
