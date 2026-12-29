import assert from "node:assert/strict";
import { test } from "node:test";
import { FastgenticClient, utf8ByteLength } from "@fastgentic/client";
test("UTF-8 bounds support native runtimes without TextEncoder", () => {
  const encoder = new TextEncoder();
  for (const text of ["", "invoice", "£42", "中", "🧾", "\ud800", "\udc00"]) {
    assert.equal(utf8ByteLength(text), encoder.encode(text).length);
  }
});
const input = { threadId: "case", runId: "run", text: "edge-a" };
const started = { type: "RUN_STARTED", threadId: "case", runId: "run" };
const end = { ...started, type: "RUN_FINISHED" };
function fixture(events) {
  let calls = 0;
  const client = new FastgenticClient({
    endpoint: "https://example.invalid",
    getAccessToken: async () => "unit-test",
    fetch: async (_url, opts) => {
      calls++;
      assert.equal(opts.credentials, "omit");
      assert.equal(opts.redirect, "error");
      return new Response(
        new ReadableStream({
          start(stream) {
            const bytes = new TextEncoder().encode(
              events
                .map((e) => "data: " + JSON.stringify(e) + "\r\n\r\n")
                .join(""),
            );
            for (let i = 0; i < bytes.length; i += 3)
              stream.enqueue(bytes.slice(i, i + 3));
            stream.close();
          },
        }),
        { headers: { "content-type": "text/event-stream" } },
      );
    },
  });
  return { client, calls: () => calls };
}
test("incremental UTF-8 decoding, CRLF and run correlation", async () => {
  const events = [
    started,
    { type: "TEXT_MESSAGE_START", messageId: "m", role: "assistant" },
    { type: "TEXT_MESSAGE_CONTENT", messageId: "m", delta: "héllo" },
    { type: "TEXT_MESSAGE_END", messageId: "m" },
    end,
  ];
  assert.deepEqual(
    await Array.fromAsync(fixture(events).client.runAgent(input)),
    events,
  );
});
test("reject incomplete, unrelated and malformed streams without repeating a POST", async () => {
  for (const events of [
    [started],
    [{ ...started, runId: "other" }],
    [started, { type: "TEXT_MESSAGE_END", messageId: "x" }],
    [started, { type: "unknown" }],
  ]) {
    const f = fixture(events);
    await assert.rejects(Array.fromAsync(f.client.runAgent(input)));
    assert.equal(f.calls(), 1);
  }
});
test("credential origin restrictions and abort", async () => {
  for (const endpoint of [
    "http://example.org",
    "https://user:x@example.org",
    "https://example.org/?token=x",
  ])
    assert.throws(
      () => new FastgenticClient({ endpoint, getAccessToken: async () => "" }),
    );
  const f = fixture([]);
  await assert.rejects(
    Array.fromAsync(f.client.runAgent(input, AbortSignal.abort())),
  );
  assert.equal(f.calls(), 0);
});

test("resume validates the returned execution and never retries rejected actions", async () => {
  const result = {
    execution: "case",
    status: "waiting",
    revision: 2,
    output_json: null,
    subscription: "review",
    failure: null,
  };
  let calls = 0;
  let reply = result;
  let expectedBody = { execution: "case" };
  const client = new FastgenticClient({
    endpoint: "https://example.invalid",
    getAccessToken: async () => "unit-test",
    fetch: async (url, init) => {
      calls++;
      assert.equal(url.pathname, "/resume");
      assert.deepEqual(JSON.parse(init.body), expectedBody);
      return Response.json(reply);
    },
  });
  assert.deepEqual(await client.resume("case"), result);
  reply = { ...result, execution: "other" };
  await assert.rejects(client.resume("case"), /identity mismatch/);
  reply = { ...result, revision: -1 };
  await assert.rejects(client.resume("case"), /Invalid execution response/);
  reply = result;
  expectedBody = { execution: "case", revision: 1 };
  assert.deepEqual(await client.resume("case", undefined, 1), result);
  await assert.rejects(client.resume("case", undefined, -1), /Invalid execution resume/);
  assert.equal(calls, 4);
});

test("reject a mismatched execution, unoffered control and invalid event cursor", async () => {
  const snapshot = {
    execution: "sample",
    status: "completed",
    revision: 5,
    output_json: "{}",
    subscription: null,
    failure: null,
  };
  let reply = {
    snapshot,
    events: [{ id: "other:2:event", kind: "claim", revision: 2 }],
    cursor: "other:2:event",
    more: false,
    reset: false,
  };
  const client = new FastgenticClient({
    endpoint: "https://example.invalid",
    getAccessToken: async () => "synthetic",
    fetch: async () => Response.json(reply),
  });
  await assert.rejects(client.history("sample"), /Invalid history event/);
  reply = {
    ...reply,
    events: [],
    cursor: null,
    snapshot: { ...snapshot, execution: "another" },
  };
  await assert.rejects(client.history("sample"), /identity mismatch/);
  reply = { protocol: 1, components: ["Unknown@1"] };
  await assert.rejects(
    client.negotiate(["NetworkTopology@1"]),
    /Incompatible session/,
  );
});

test("concurrent SDK reads share credential renewal and a later call can refresh", async () => {
  let tokens = 0;
  const client = new FastgenticClient({
    endpoint: "https://example.invalid",
    getAccessToken: async () => {
      tokens++;
      await new Promise((resolve) => setTimeout(resolve, 10));
      return "temporary";
    },
    fetch: async () =>
      Response.json({ protocol: 1, capabilities: ["network.topology"] }),
  });
  await Promise.all([client.discover(), client.discover()]);
  assert.equal(tokens, 1);
  await client.discover();
  assert.equal(tokens, 2);
});

test("opening review notes binds the evidence digest and revision to the response", async () => {
  const original = "a".repeat(64);
  let response = {
    revision: 2,
    original,
    phase: "claimed",
    findings: "Check the source.",
  };
  const client = new FastgenticClient({
    endpoint: "https://example.invalid",
    getAccessToken: async () => "unit-test",
    fetch: async (_url, request) => {
      assert.deepEqual(JSON.parse(request.body), {
        task: "task-a",
        revision: 2,
        original,
        action: { op: "open" },
      });
      return Response.json(response);
    },
  });
  assert.deepEqual(await client.openReview("task-a", 2, original), {
    phase: "claimed",
    findings: "Check the source.",
  });
  for (const change of [
    { original: "b".repeat(64) },
    { revision: 1 },
    { findings: "x".repeat(2049) },
  ]) {
    response = {
      revision: 2,
      original,
      phase: "claimed",
      findings: null,
      ...change,
    };
    await assert.rejects(
      client.openReview("task-a", 2, original),
      /Invalid review response/,
    );
  }
});

test("attested document import transmits the original and task revision", async () => {
  const original = "a".repeat(64),
    bytes = new Uint8Array([0, 1, 2]);
  const hash = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
  const reviewed = Array.from(hash, (b) =>
    b.toString(16).padStart(2, "0"),
  ).join("");
  const client = new FastgenticClient({
    endpoint: "https://example.invalid",
    getAccessToken: async () => "unit-test",
    fetch: async (_url, req) => {
      assert.deepEqual(JSON.parse(req.body), {
        task: "task-a",
        revision: 3,
        original,
        base64: "AAEC",
      });
      return Response.json({ original, reviewed });
    },
  });
  assert.equal(
    await client.importReviewedDocument("task-a", bytes, undefined, {
      revision: 3,
      original,
    }),
    reviewed,
  );
  await assert.rejects(
    client.importReviewedDocument("task-a", bytes, undefined, {
      revision: -1,
      original,
    }),
    /Invalid attested version/,
  );
});

test("event delivery validates the reference and the durable receipt", async () => {
  let calls = 0;
  const event = {
    execution: "abc",
    revision: 2,
    subscription: "review-case",
    event_id: "completion",
    payload: {},
  };
  const client = new FastgenticClient({
    endpoint: "https://example.invalid",
    getAccessToken: async () => "test",
    fetch: async (url, request) => {
      calls++;
      assert.ok(String(url).endsWith("/deliver"));
      assert.deepEqual(JSON.parse(request.body), event);
      return Response.json({
        execution: "abc",
        revision: calls === 3 ? 2 : 3,
        status: calls === 1 ? "runnable" : "completed",
        output_json: null,
        subscription: null,
        failure: null,
      });
    },
  });
  await assert.rejects(
    client.deliver({ ...event, revision: -1 }),
    /Invalid delivery/,
  );
  assert.equal((await client.deliver(event)).revision, 3);
  assert.equal((await client.deliver(event)).status, "completed");
  await assert.rejects(client.deliver(event), /Invalid event delivery receipt/);
  assert.equal(calls, 3);
});

test("execution state checks the cursor and execution identity without a mutating request", async () => {
  const snapshot = {
    execution: "case",
    status: "waiting",
    revision: 9,
    output_json: null,
    subscription: "review",
    failure: null,
  };
  const response = {
    version: 1,
    execution: "case",
    application_digest: "a".repeat(64),
    cursor: 9,
    snapshot,
  };
  let reply = response;
  let request;
  const client = new FastgenticClient({
    endpoint: "https://example.invalid",
    getAccessToken: async () => "test-token",
    fetch: async (url, init) => {
      assert.equal(url.pathname, "/execution-state");
      request = JSON.parse(init.body);
      return Response.json(reply);
    },
  });
  assert.equal((await client.executionState("case", 3)).snapshot.revision, 9);
  assert.deepEqual(request, { execution: "case", after: 3 });
  reply = { ...response, snapshot: null };
  assert.equal((await client.executionState("case", 9)).snapshot, null);
  await assert.rejects(
    client.executionState("case", 8),
    /Invalid execution state/,
  );
  reply = { ...response, redacted: true };
  assert.equal((await client.executionState("case", 9)).snapshot.output_json, null);
  reply = { ...reply, snapshot: { ...snapshot, output_json: "{}" } };
  await assert.rejects(client.executionState("case", 9), /identity mismatch/);
  reply = { ...response, snapshot: { ...snapshot, execution: "other" } };
  await assert.rejects(client.executionState("case"), /identity mismatch/);
});

test("accept one negotiated AG-UI snapshot and reject malformed state", async () => {
  const optedIn = { ...input, stateSnapshots: true };
  const state = {
    type: "STATE_SNAPSHOT",
    snapshot: { decision: "review", total: 4 },
  };
  assert.deepEqual(
    await Array.fromAsync(
      fixture([started, state, end]).client.runAgent(optedIn),
    ),
    [started, state, end],
  );
  await assert.rejects(
    Array.fromAsync(fixture([started, state, end]).client.runAgent(input)),
    /Unexpected AG-UI state snapshot/,
  );
  for (const snapshot of [
    { unknown: { nested: true } },
    { oversize: "x".repeat(2049) },
    JSON.parse('{"__proto__":true}'),
  ]) {
    const wire = [started, { type: "STATE_SNAPSHOT", snapshot }, end];
    await assert.rejects(
      Array.fromAsync(fixture(wire).client.runAgent(optedIn)),
    );
  }
  await assert.rejects(
    Array.fromAsync(
      fixture([started, state, state, end]).client.runAgent(optedIn),
    ),
    /Unexpected AG-UI state snapshot/,
  );
});

test("journal subscriptions retain the versioned cursor and use read-only pages", async () => {
  const event = {
    id: "case:2:event-delivered",
    kind: "event-delivered",
    revision: 2,
  };
  const cursor = "case:1:transition";
  const requests = [];
  const client = new FastgenticClient({
    endpoint: "https://example.invalid",
    getAccessToken: async () => "test-token",
    fetch: async (url, init) => {
      requests.push([url.pathname, JSON.parse(init.body)]);
      return Response.json({
        version: 1,
        application_digest: "a".repeat(64),
        snapshot: {
          execution: "case",
          status: "completed",
          revision: 2,
          output_json: null,
          subscription: null,
          failure: null,
        },
        cursor: event.id,
        events: [event],
        more: false,
        reset: false,
      });
    },
  });
  const pages = await Array.fromAsync(
    client.subscribe("case", { after: cursor, source: "journal" }),
  );
  assert.deepEqual(requests, [
    ["/execution-transitions", { execution: "case", after: cursor }],
  ]);
  assert.deepEqual(
    pages.map((page) => page.events),
    [[event]],
  );
});

test("a journal subscription rejects a different artifact on the next page", async () => {
  let call = 0;
  const client = new FastgenticClient({
    endpoint: "https://example.invalid",
    getAccessToken: async () => "test-token",
    fetch: async () => {
      const revision = ++call;
      const event = { id: `case:${revision}:transition`, kind: "transition", revision };
      return Response.json({
        version: 1,
        application_digest: (revision === 1 ? "a" : "b").repeat(64),
        snapshot: {
          execution: "case",
          status: "completed",
          revision: 2,
          output_json: null,
          subscription: null,
          failure: null,
        },
        cursor: event.id,
        events: [event],
        more: revision === 1,
        reset: false,
      });
    },
  });
  const journal = client.subscribe("case", { source: "journal" });
  assert.equal((await journal.next()).value.cursor, "case:1:transition");
  await assert.rejects(journal.next(), /artifact changed/);
});

test("presentation reads preserve compatibility with wrapped signed specs", async () => {
  const spec = { root: "answer", elements: {} };
  const client = new FastgenticClient({
    endpoint: "https://example.invalid",
    getAccessToken: async () => "test-token",
    fetch: async () => Response.json({
      execution: "case",
      application_digest: "a".repeat(64),
      spec: { spec },
    }),
  });
  assert.deepEqual((await client.presentation("case")).spec, spec);
});

test("presentation actions submit only the issued reference and execution", async () => {
  const reference = "a".repeat(64);
  const client = new FastgenticClient({
    endpoint: "https://example.invalid",
    getAccessToken: async () => "test-token",
    fetch: async (url, init) => {
      assert.equal(url.pathname, "/presentation-action");
      assert.deepEqual(JSON.parse(init.body), { execution: "case", reference });
      return Response.json({
        execution: "case", revision: 3, status: "runnable",
        subscription: null, failure: null, output_json: null,
      });
    },
  });
  await assert.rejects(client.performPresentationAction("case", "fake"), /reference/);
  assert.equal((await client.performPresentationAction("case", reference)).revision, 3);
});

test("execution observation correlates an authorized presentation and durable result", async () => {
  const digest = "a".repeat(64);
  const client = new FastgenticClient({
    endpoint: "https://example.invalid",
    getAccessToken: async () => "test-token",
    fetch: async (url, init) => {
      assert.equal(url.pathname, "/execution-transitions");
      assert.equal(JSON.parse(init.body).include_presentation, true);
      return Response.json({
        version: 1, application_digest: digest, cursor: null, events: [], reset: false, more: false,
        snapshot: {
          execution: "case", revision: 2, status: "completed",
          subscription: null, failure: null, output_json: '"ready"',
        },
        presentation: { execution: "case", application_digest: digest, revision: 2, spec: null, patches: [] },
      });
    },
  });
  const [page] = await Array.fromAsync(client.observeExecution("case"));
  assert.equal(page.version, 1);
  assert.equal(page.presentation.revision, 2);
  assert.equal(page.fallback, '"ready"');
  assert.deepEqual(page.events.map((event) => event.type), [
    "TEXT_MESSAGE_START", "TEXT_MESSAGE_CONTENT", "TEXT_MESSAGE_END", "STATE_SNAPSHOT", "CUSTOM",
  ]);
});


test("a terminal snapshot does not stop observation before the journal catches up", async () => {
  let reads = 0;
  const id = "case:2:transition";
  const client = new FastgenticClient({
    endpoint: "https://example.invalid",
    getAccessToken: async () => "test-token",
    fetch: async () => {
      const caughtUp = ++reads > 1;
      return Response.json({
        version: 1, application_digest: "a".repeat(64),
        cursor: caughtUp ? id : null, reset: false, more: false, caught_up: caughtUp,
        events: caughtUp ? [{ id, kind: "transition", revision: 2 }] : [],
        snapshot: {
          execution: "case", revision: 2, status: "completed",
          subscription: null, failure: null, output_json: null,
        },
      });
    },
  });
  const pages = await Array.fromAsync(client.subscribe("case", { source: "journal" }));
  assert.equal(pages.length, 2);
  assert.equal(pages[1].events[0].id, id);
});

test("small attachment uploads bind the receipt to the selected bytes", async () => {
  const file = new File(["abc"], "review.txt");
  const digest = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
  const source = { application: "files", capability: "put" };
  let bytes = 3;
  let calls = 0;
  const client = new FastgenticClient({
    endpoint: "https://example.invalid",
    getAccessToken: async () => "unit-test",
    fetch: async (url, init) => {
      calls++;
      assert.equal(url.pathname, "/invoke/files.put");
      assert.deepEqual(JSON.parse(init.body), { data_hex: "616263" });
      return Response.json({
        execution: "attachment", status: "completed", revision: 1,
        subscription: null, failure: null, output_json: JSON.stringify({ digest, bytes }),
      });
    },
  });
  assert.deepEqual(await client.putAttachment(source, file), { reference: digest, name: file.name });
  bytes = 2;
  await assert.rejects(client.putAttachment(source, file), /Attachment receipt mismatch/);
  await assert.rejects(client.putAttachment(source, new File([new Uint8Array(2049)], "large.txt")), /Invalid attachment/);
  assert.equal(calls, 2);
});

test("streamed journal frames resume from the last cursor across response windows", async () => {
  const digest = "b".repeat(64);
  const requests = [];
  const client = new FastgenticClient({
    endpoint: "https://example.invalid",
    getAccessToken: async () => "test-token",
    fetch: async (_url, init) => {
      assert.equal(init.headers.Accept, "application/x-ndjson");
      requests.push(JSON.parse(init.body).after);
      const revision = requests.length;
      const id = `case:${revision}:transition`;
      const event = JSON.stringify({
        version: 1, application_digest: digest, cursor: id, reset: false, more: false,
        events: [{ id, kind: "transition", revision }],
        snapshot: {
          execution: "case", revision, status: revision === 1 ? "running" : "completed",
          subscription: null, failure: null, output_json: revision === 1 ? null : JSON.stringify("Complete"),
        },
        presentation: { execution: "case", application_digest: digest, revision, spec: null },
      }) + "\n";
      return new Response(new ReadableStream({
        start(stream) {
          stream.enqueue(new TextEncoder().encode(event.slice(0, 10)));
          stream.enqueue(new TextEncoder().encode(event.slice(10)));
          stream.close();
        },
      }), { headers: { "content-type": "application/x-ndjson" } });
    },
  });
  const pages = await Array.fromAsync(client.observeExecution("case", { transport: "stream" }));
  assert.deepEqual(requests, [null, "case:1:transition"]);
  assert.deepEqual(pages.map(page => page.snapshot.status), ["running", "completed"]);
  assert.equal(pages[1].fallback, '"Complete"');
});

test("webchat observation interoperates with an older JSON journal gateway", async () => {
  const requests = [];
  const digest = "c".repeat(64);
  const client = new FastgenticClient({
    endpoint: "https://example.invalid",
    getAccessToken: async () => "test-token",
    fetch: async (url, init) => {
      requests.push([url.pathname, init.headers.Accept, JSON.parse(init.body).after]);
      return Response.json({
        version: 1, application_digest: digest, cursor: "case:1:final", reset: false, more: false,
        events: [{ id: "case:1:final", kind: "completed", revision: 1 }],
        snapshot: {
          execution: "case", revision: 1, status: "completed",
          subscription: null, failure: null, output_json: null,
        },
        presentation: { execution: "case", application_digest: digest, revision: 1, spec: null },
      });
    },
  });
  const [frame] = await Array.fromAsync(client.observeExecution("case", { transport: "stream" }));
  assert.equal(frame.snapshot.status, "completed");
  assert.deepEqual(requests, [
    ["/execution-transitions", "application/x-ndjson", null],
    ["/execution-transitions", "application/json", null],
  ]);
});

test("work screens forward only the submitted action and reject invalid pages and grants", async () => {
  const page = { history: false, task: null, page: 0 };
  const queues = ["sale", "discount"];
  const submit = { reference: "a".repeat(64), text: "Revise terms" };
  let calls = 0;
  const client = new FastgenticClient({
    endpoint: "https://example.invalid/",
    getAccessToken: async () => "unit-test",
    fetch: async (url, options) => {
      assert.equal(url.pathname, "/workforce/review");
      assert.equal(options.headers.Authorization, "Bearer unit-test");
      assert.deepEqual(JSON.parse(options.body), {
        work: "screen",
        queues,
        ...page,
        submit,
      });
      calls++;
      if (calls === 2) return new Response(null, { status: 403 });
      return Response.json({
        spec: {},
        actions: [],
        page: { ...page, page: calls === 1 ? 0 : -1 },
      });
    },
  });
  await assert.rejects(
    client.workScreen(["@authorized", "sale"], page),
    /Invalid work request/,
  );
  await assert.rejects(
    client.workScreen(["../sale"], page),
    /Invalid work request/,
  );
  await assert.rejects(
    client.workScreen(queues, page, { reference: "approve" }),
    /Invalid work request/,
  );
  assert.equal(calls, 0);
  assert.deepEqual((await client.workScreen(queues, page, submit)).page, page);
  await assert.rejects(
    client.workScreen(queues, page, submit),
    /request rejected/,
  );
  await assert.rejects(
    client.workScreen(queues, page, submit),
    /Invalid work screen/,
  );
  assert.equal(calls, 3);
});

test("assignment lookup uses only the read endpoint and validates the receipt", async () => {
  let calls=0;
  const client=new FastgenticClient({
    endpoint:"https://example.invalid",
    getAccessToken: async () => "unit-test",
    fetch:async (url,opts)=>{
      calls++;
      assert.equal(new URL(url).pathname,"/assignment/files.review");
      assert.equal(opts.method,"POST");
      assert.deepEqual(JSON.parse(opts.body),{ref:"one"});
      return Response.json(calls===1?null:{unexpected:true});
    },
  });
  const request={application:"files",capability:"review",input:{ref:"one"}};
  assert.equal(await client.lookupAssignment(request),null);
  await assert.rejects(client.lookupAssignment(request));
  await assert.rejects(client.lookupAssignment({...request,capability:"bad/name"}));
  assert.equal(calls,2);
});

test("review offers use one bounded read and reject substituted or duplicate executions", async () => {
  const offer = { execution: "b", revision: 2, actions: [
    {id: "confirm", label: "Confirm", reference: "a".repeat(64)}
  ]};
  let offers = [offer], calls = 0;
  const client = new FastgenticClient({
    endpoint: "https://example.invalid",
    getAccessToken: async () => "test-token",
    fetch: async (url, init) => {
      calls++;
      assert.equal(url.pathname, "/presentation-actions");
      assert.deepEqual(JSON.parse(init.body), {executions: ["a", "b"]});
      return Response.json({offers});
    },
  });
  for (const invalid of [[], ["a", "a"], ["x/"], Array.from({length:25}, (_,i)=>String(i))])
    await assert.rejects(client.presentationOffers(invalid), /candidates/);
  assert.equal(calls, 0);
  const read = () => client.presentationOffers(["a", "b"]);
  assert.deepEqual(await read(), [offer]);
  assert.equal(calls, 1);
  offers = [];
  assert.deepEqual(await read(), []);
  for (offers of [[offer,offer], [{...offer, execution:"c"}], [{...offer, revision:-1}],
    [{...offer, actions:[]}], [{...offer, actions:[{...offer.actions[0], reference:"forged"}]}]])
    await assert.rejects(read(), /offer|action/);
});

test("assignment discovery sends no identity or execution IDs and rejects ambiguous replies", async () => {
  const offer = { execution: "fresh", submitter: "sender", revision: 3,
    actions: [{id: "accept", label: "Accept", reference: "c".repeat(64)}] };
  let offers = [offer], calls = 0;
  const client = new FastgenticClient({
    endpoint: "https://example.invalid",
    getAccessToken: async () => "test-token",
    fetch: async (url, init) => {
      calls++;
      assert.equal(url.pathname, "/presentation-actions");
      assert.deepEqual(JSON.parse(init.body), { executions: { route: "order", subscription: "review" } });
      return Response.json({offers});
    },
  });
  await assert.rejects(client.assignedOffers("order", "invalid:scope"), /filter/);
  assert.equal(calls, 0);
  const read = () => client.assignedOffers("order", "review");
  assert.deepEqual(await read(), [offer]);
  for (offers of [[offer, offer], [{...offer, submitter: ""}], [{...offer, execution: null}],
    [{...offer, actions: []}], Array(25).fill(offer)]) await assert.rejects(read(), /assigned|assignment/);
});
