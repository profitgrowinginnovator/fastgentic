// Read-only synthetic workspace entry. Do not repeat mutations or resumes on timeout.
import assert from "node:assert/strict";
export async function checkEntry(url, invitation) {
  const endpoint = new URL(url);
  assert.equal(endpoint.hostname, "127.0.0.1");
  const post = (route, token) =>
    fetch(new URL(route, endpoint), {
      method: "POST",
      redirect: "error",
      headers: {
        Authorization: "Bearer " + token,
        "Content-Type": "application/json",
      },
      body: "{}",
      signal: AbortSignal.timeout(285000),
    });
  const start = Date.now();
  for (let attempt = 0; attempt < 2; attempt++) {
    const auth = await post("/local-access-token", invitation);
    assert.equal(auth.status, 200);
    const res = await post(
      "/invoke/matter_portfolio.entry",
      (await auth.json()).access_token,
    );
    console.log(
      "Entry read",
      attempt + 1,
      res.status,
      Date.now() - start,
      "ms",
    );
    if (res.status === 503 && attempt === 0) {
      await res.text();
      continue;
    }
    assert.equal(res.status, 200);
    assert.equal((await res.json()).status, "completed");
    return;
  }
}
