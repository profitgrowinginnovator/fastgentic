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

// Verify the actual waiting offer, including a reference learned by a different
// client. Never deliver an action as its authorised owner from this probe.
export async function verifyPrivateOffer(url, owner, peer, execution, discovery) {
  const base = new URL(url);
  assert.equal(base.hostname, "127.0.0.1");
  const request = (path, credential, body = {}) =>
    fetch(new URL(path, base), {
      method: "POST",
      redirect: "error",
      signal: AbortSignal.timeout(30000),
      headers: {
        Authorization: "Bearer " + credential,
        "Content-Type": "application/json",
      },
      body: JSON.stringify(body),
    });
  const sessions = [];
  const open = async (invitation) => {
    const res = await request("/local-access-token", invitation);
    assert.equal(res.status, 200);
    const { access_token } = await res.json();
    assert.ok(typeof access_token === "string" && access_token.length > 0);
    sessions.push(access_token);
    return access_token;
  };
  try {
    const assigned = await open(owner);
    const other = await open(peer);
    const offer = async () => {
      const res = await request("/presentation-actions", assigned, {
        execution,
      });
      assert.equal(res.status, 200);
      const value = await res.json();
      assert.equal(value.execution, execution);
      assert.ok(
        Number.isSafeInteger(value.revision) && value.actions.length > 0,
      );
      return value;
    };
    const before = await offer();
    if (discovery) {
      const body = { executions: discovery.filter };
      const found = await request("/presentation-actions", assigned, body);
      assert.equal(found.status, 200);
      assert.deepEqual(await found.json(), { offers: [{ ...before, submitter: discovery.submitter }] });
      for (const [token, filter] of [[other, body.executions],
        [assigned, { ...body.executions, route: "unassigned" }]]) {
        const denied = await request("/presentation-actions", token, { executions: filter });
        assert.equal(denied.status, 422);
        assert.deepEqual(await denied.json(), { error: "request rejected" });
      }
      console.log("Verified private discovery, submitter isolation and route denial");
    }
    // Existing published CLIs support only the single-execution query.
    if (process.env.FASTGENTIC_TEST_OFFERS === "1") {
      const candidates = { executions: ["absent-execution", execution] };
      for (const [token, expected] of [[assigned, [before]], [other, []]]) {
        const response = await request("/presentation-actions", token, candidates);
        assert.equal(response.status, 200);
        assert.deepEqual(await response.json(), { offers: expected });
      }
      for (const body of [{ executions: [execution, execution] }, { ...candidates, execution }]) {
        assert.equal((await request("/presentation-actions", assigned, body)).status, 400);
      }
      console.log("Verified authorized offer list and hidden unavailable candidates");
    }
    const reference = before.actions[0].reference;
    assert.ok(/^[0-9a-f]{64}$/.test(reference));
    for (const [path, body] of [
      ["/presentation-actions", { execution }],
      ["/presentation-action", { execution, reference }],
    ]) {
      const res = await request(path, other, body);
      assert.equal(res.status, 422);
      assert.deepEqual(await res.json(), { error: "request rejected" });
    }
    assert.deepEqual(await offer(), before);
  } finally {
    for (const token of sessions) await request("/logout", token);
  }
}
