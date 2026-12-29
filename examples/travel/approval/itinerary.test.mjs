import assert from "node:assert/strict";
import { test } from "node:test";
import { itineraryRecord } from "../runtime.mjs";

const row = {
  case_id: "A",
  history: '["opened","approved","booked"]',
  policy: '{"id":"travel-fares"}',
  offers: '[{"option":"flight-1930"}]',
  reference: "DEMO-A",
};
const receipt = (changes) => ({
  status: "completed",
  output_json: JSON.stringify({ ...row, ...changes }),
});

test("one itinerary read preserves ordered history, policy and offers", () => {
  assert.deepEqual(itineraryRecord(receipt(), "A"), {
    ...row,
    history: ["opened", "approved", "booked"],
    policy: { id: "travel-fares" },
    offers: [{ option: "flight-1930" }],
  });
});

test("reject incomplete, mismatched and malformed itinerary responses without disclosing data", () => {
  for (const invalid of [
    { ...receipt(), status: "waiting" },
    { ...receipt(), output_json: "private itinerary" },
    receipt({ case_id: "B" }),
    receipt({ history: "[1]" }),
    receipt({ offers: "{}" }),
    receipt({ policy: "null" }),
    receipt({ policy: "[]" }),
    receipt({ policy: "private policy" }),
  ])
    assert.throws(() => itineraryRecord(invalid, "A"), {
      message: /^(Incomplete itinerary read|Invalid itinerary projection)$/,
    });
});
