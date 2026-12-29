import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { randomBytes } from "node:crypto";
import { once } from "node:events";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { DatabaseSync } from "node:sqlite";
import { fileURLToPath } from "node:url";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StreamableHTTPClientTransport } from "@modelcontextprotocol/sdk/client/streamableHttp.js";

const work = await mkdtemp(join(tmpdir(), "fg-supplier-"));
async function exercise(role, restart = false, scoped = false, crash = false) {
  const subject = crash ? "CRASH1" : "C1";
  const bearer = randomBytes(32).toString("hex");
  const settings = join(work, role + ".json");
  await writeFile(
    settings,
    JSON.stringify({
      role,
      case_id: role === "recovery" || scoped ? subject : undefined,
      crash_probe: crash && role === "booking",
      bearer,
      port: 0,
      flight: scoped ? "FG101" : undefined,
      simulate_sold_out: scoped,
      unavailable_at_booking: restart ? ["train-1840"] : [],
    }),
    { mode: 0o600 },
  );
  const child = spawn(
    process.execPath,
    [fileURLToPath(new URL("peer.mjs", import.meta.url)), settings],
    { stdio: ["ignore", "pipe", "inherit"] },
  );
  const exit = once(child, "exit");
  const lines = createInterface({ input: child.stdout });
  const client = new Client({ name: "supplier-check", version: "1" });
  try {
    const [url] = await Promise.race([
      once(lines, "line", { signal: AbortSignal.timeout(10000) }),
      exit.then(() => {
        throw new Error("supplier exited");
      }),
    ]);
    assert.equal(
      (
        await fetch(url, {
          headers: { Authorization: "Bearer wrong" },
          signal: AbortSignal.timeout(5000),
        })
      ).status,
      403,
    );
    await client.connect(
      new StreamableHTTPClientTransport(new URL(url), {
        requestInit: { headers: { Authorization: "Bearer " + bearer } },
      }),
    );
    const names = (await client.listTools({})).tools.map((t) => t.name).sort();
    const call = (name, args) => client.callTool({ name, arguments: args });
    if (role === "calendar") {
      assert.deepEqual(names, ["maintenance_window"]);
      const window = await call("maintenance_window", { node: "edge-a" });
      assert.equal(window.isError, false);
      assert.deepEqual(window.structuredContent, {
        node: "edge-a",
        scheduled: false,
      });
      assert.equal(
        (await call("maintenance_window", { node: "edge-b" })).isError,
        true,
      );
    } else if (role === "recovery") {
      assert.deepEqual(names, ["lookup_booking"]);
      const lookup = (case_id) => call("lookup_booking", { case_id });
      for (let i = 0; i < 2; i++) {
        const result = await lookup(subject);
        assert.equal(result.isError, false);
        assert.deepEqual(result.structuredContent, {
          case_id: subject,
          option: "train-1840",
          reference: "DEMO-" + subject,
        });
      }
      assert.equal((await lookup("C2")).isError, true);
      assert.equal(
        (await call("book_option", { case_id: "C3", option: "train-1840" }))
          .isError,
        true,
      );
    } else if (role === "research" && scoped) {
      assert.deepEqual(names, ["flight_status", "search_alternatives"]);
      for (const tool of names) {
        const valid = { case_id: "C1", flight: "FG101" };
        const result = await call(tool, valid);
        assert.equal(result.isError, false);
        assert.equal(result.structuredContent.case_id, "C1");
        assert.equal(result.structuredContent.flight, "FG101");
        for (const invalid of [
          { ...valid, case_id: "C2" },
          { ...valid, flight: "FG216" },
        ]) {
          assert.equal((await call(tool, invalid)).isError, true);
        }
      }
    } else if (role === "research") {
      assert.deepEqual(names, ["flight_status", "search_alternatives"]);
      assert.equal(
        (await call("flight_status", { flight: "FG101" })).structuredContent
          .status,
        "cancelled",
      );
      assert.deepEqual(
        (
          await call("search_alternatives", { flight: "FG216" })
        ).structuredContent.offers.map((o) => o.fare_gbp),
        [145, 385],
      );
      assert.equal(
        (await call("book_option", { case_id: "C1", option: "train-1840" }))
          .isError,
        true,
      );
    } else {
      assert.deepEqual(names, ["book_option"]);
      const rail = {
        flight: "FG101",
        mode: "train",
        currency: "GBP",
        fare_gbp: 145,
        departure: "18:40",
        arrival: "21:05",
      };
      const air = {
        flight: "FG101",
        mode: "flight",
        currency: "GBP",
        fare_gbp: 385,
        departure: "19:30",
        arrival: "20:50",
      };
      const book = (case_id, option, changes) =>
        call("book_option", {
          case_id,
          option,
          ...(scoped ? (option === "train-1840" ? rail : air) : {}),
          ...changes,
        });
      if (scoped && !restart && !crash) {
        // Submit an otherwise valid booking before and after an authorized reservation.
        const db = new DatabaseSync(join(work, "bookings.sqlite"), { readOnly: true });
        try {
          const snapshot = () => ["bookings", "booking_terms"].map(table =>
            db.prepare("SELECT * FROM " + table + " ORDER BY case_id").all());
          const before = snapshot();
          for (const auth of [{}, { Authorization: "Bearer wrong" }]) {
            const response = await fetch(url, {
              method: "POST",
              headers: { ...auth, "Content-Type": "application/json", Accept: "application/json, text/event-stream" },
              body: JSON.stringify({
                jsonrpc: "2.0", id: 1, method: "tools/call",
                params: { name: "book_option", arguments: { case_id: subject, option: "train-1840", ...rail } },
              }),
              signal: AbortSignal.timeout(5000),
            });
            assert.equal(response.status, 403);
            assert.deepEqual(snapshot(), before);
          }
          console.log("Missing and invalid credentials denied, reservations unchanged", before[0].length);
        } finally {
          db.close();
        }
      }
      if (crash) {
        // Observe the commit independently, then stop only this disposable
        // supplier while its response is delayed. Never repeat the mutation.
        const lost = assert.rejects(book(subject, "train-1840"));
        // The observer can meet SQLite's exclusive lock during COMMIT.
        // Bound lock waits as well as polling under the delayed response.
        const deadline = performance.now() + 5000;
        const db = new DatabaseSync(join(work, "bookings.sqlite"), {
          readOnly: true,
          timeout: 1000,
        });
        try {
          const lookup = db.prepare(
            "SELECT option FROM bookings JOIN booking_terms USING(case_id) WHERE case_id=?",
          );
          let booking = lookup.get(subject);
          while (!booking && performance.now() < deadline) {
            await new Promise((resolve) => setTimeout(resolve, 50));
            booking = lookup.get(subject);
          }
          assert.equal(booking?.option, "train-1840");
        } finally {
          db.close();
          child.kill("SIGKILL");
          await lost;
        }
        return;
      }
      if (scoped) {
        const missing = await call("book_option", {
          case_id: "C1",
          option: "train-1840",
        });
        assert.equal(missing.isError, true);
        for (const [field, value] of Object.entries({
          ...air,
          currency: "EUR",
          flight: "FG216",
        }))
          assert.equal(
            (await book("C1", "train-1840", { [field]: value })).isError,
            true,
            field,
          );
      }
      const first = await book("C1", "train-1840");
      assert.equal(first.structuredContent.reference, "DEMO-C1");
      if (scoped) assert.equal(first.isError, false);
      assert.equal((await book("C1", "flight-1930")).isError, true);
      if (scoped) {
        assert.equal((await book("C2", "flight-1930")).isError, true);
        assert.equal((await book("C3", "train-1840")).isError, true);
      }
      if (restart) {
        assert.equal((await book("C2", "train-1840")).isError, true);
        assert.equal(
          (await book("C2", "flight-1930")).structuredContent.reference,
          "DEMO-C2",
        );
      }
    }
  } finally {
    await client.close();
    child.kill();
    await exit;
  }
}
try {
  await exercise("calendar");
  await exercise("research");
  await exercise("research", false, true);
  await exercise("booking", false, true);
  await exercise("booking");
  await exercise("booking", true);
  await exercise("booking", false, true);
  await exercise("recovery");
  await exercise("booking", false, true, true);
  await exercise("recovery", false, false, true);
  const db = new DatabaseSync(join(work, "bookings.sqlite"), {
    readOnly: true,
  });
  try {
    const terms = db.prepare("SELECT case_id, terms FROM booking_terms ORDER BY case_id").all();
    assert.equal(terms.length, 2);
    assert.equal(terms[1].case_id, "CRASH1");
    assert.equal(terms[1].terms, terms[0].terms);
    assert.equal(terms[0].case_id, "C1");
    assert.deepEqual(JSON.parse(terms[0].terms), [
      "FG101",
      "train",
      "GBP",
      145,
      "18:40",
      "21:05",
    ]);
    assert.deepEqual(
      db
        .prepare("SELECT option FROM bookings ORDER BY case_id")
        .all()
        .map((row) => row.option),
      ["train-1840", "flight-1930", "train-1840"],
    );
  } finally {
    db.close();
  }
  console.log(
    "Passed research, role restrictions, booking, lost-response recovery, restart, replay, conflict and independent SQLite inspection",
  );
} finally {
  await rm(work, { recursive: true, force: true });
}
