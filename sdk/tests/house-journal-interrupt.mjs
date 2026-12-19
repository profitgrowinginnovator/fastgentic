// A second authenticated observer disconnects after the first stream page.
// Observe the provider's lock only to time cancellation. Never read the
// database, resend the user decision or remove a lock here.
import { watch, existsSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";

export async function interruptJournal(url, invitation, project, execution) {
  const base = new URL(url);
  assert.equal(base.hostname, "127.0.0.1");
  assert.equal(typeof execution, "string");
  const post = (route, token, input, signal, accept = "application/json") =>
    fetch(new URL(route, base), {
      method: "POST",
      redirect: "error",
      headers: {
        Authorization: "Bearer " + token,
        "Content-Type": "application/json",
        Accept: accept,
      },
      body: JSON.stringify(input),
      signal,
    });
  const subscribe = async (signal) => {
    const auth = await post("/local-access-token", invitation, {}, signal);
    assert.equal(auth.status, 200);
    const stream = await post(
      "/execution-transitions",
      (await auth.json()).access_token,
      { execution, after: null, include_presentation: true },
      signal,
      "application/x-ndjson",
    );
    assert.equal(stream.status, 200);
    const reader = stream.body.getReader();
    let text = "";
    const decoder = new TextDecoder();
    while (!text.includes("\n")) {
      const next = await reader.read();
      assert.equal(next.done, false);
      text += decoder.decode(next.value, { stream: true });
      assert(text.length < 262144);
    }
    const page = JSON.parse(text.split("\n")[0]);
    assert.equal(page.snapshot.execution, execution);
    return reader;
  };
  const controller = new AbortController();
  const reader = await subscribe(
    AbortSignal.any([controller.signal, AbortSignal.timeout(15000)]),
  );
  const state = join(project, "state");
  const observer = watch(state, (_, name) => {
    if (name === "executions.sqlite.lock" && existsSync(join(state, name)))
      controller.abort();
  });
  try {
    while (!controller.signal.aborted) {
      const frame = await reader.read();
      assert(
        !frame.done,
        "stream closed before an in-flight read was observed",
      );
    }
  } catch (err) {
    if (!controller.signal.aborted || err.name !== "AbortError") throw err;
  } finally {
    observer.close();
  }
  assert(controller.signal.aborted);
  const next = await subscribe(AbortSignal.timeout(15000));
  await next.cancel();
  console.log("Journal reconnected after interrupted stream");
}
