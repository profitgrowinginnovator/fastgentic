import { OfferCoordination } from "./offer-coordination.jsx";
import React, { useEffect, useRef, useState } from "react";
import { FastgenticRecordTable } from "@fastgentic/react";
const spec = {
  component: "RecordTable@1",
  title: "Private estate listings",
  key: "case_id",
  columns: [
    { field: "case_id", label: "Case", format: "text" },
    { field: "property", label: "Property", format: "text" },
    { field: "price", label: "Intake price", format: "gbp-pence" },
    { field: "stage", label: "Stage at intake", format: "text" },
  ],
};
export function Portfolio({ session }) {
  const [search, setSearch] = useState(""),
    [filter, setFilter] = useState("all"),
    [sort, setSort] = useState("reference"),
    [page, setPage] = useState(null),
    [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  const active = useRef(null);
  useEffect(() => () => active.current?.abort(), []);
  async function browse(offset, criteria) {
    if (active.current) return;
    const request = criteria ?? { search, filter, sort },
      controller = new AbortController();
    active.current = controller;
    setBusy(true);
    setError("");
    try {
      const reply = await session.client.invoke(
        {
          application: "estatefirm",
          capability: "browse_sales",
          input: { ...request, offset, size: 2 },
        },
        controller.signal,
      );
      if (reply.status !== "completed") throw Error();
      const result = JSON.parse(reply.output_json),
        rows = JSON.parse(result.rows);
      if (
        !Number.isSafeInteger(result.total) ||
        result.total < 0 ||
        !Array.isArray(rows) ||
        rows.length > 2
      )
        throw Error();
      if (!controller.signal.aborted)
        setPage({ rows, total: result.total, offset, criteria: request });
    } catch {
      if (!controller.signal.aborted) {
        setPage(null);
        setError(
          "The sales book could not be retrieved. Check access and try the search again.",
        );
      }
    } finally {
      if (!controller.signal.aborted) {
        active.current = null;
        setBusy(false);
      }
    }
  }
  return (
    <section aria-busy={busy}>
      <h1>Sales portfolio</h1>
      {session.routes.includes("estatefirm.circulate_survey_offer") && (
        <OfferCoordination session={session} />
      )}
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void browse(0);
        }}
      >
        <label>
          Find a property
          <input
            maxLength={80}
            value={search}
            onChange={(e) => setSearch(e.target.value)}
          />
        </label>
        <label>
          Listing stage
          <select value={filter} onChange={(e) => setFilter(e.target.value)}>
            <option value="all">All stages</option>
            <option value="listed">Listed</option>
            <option value="offer_received">Offer received</option>
            <option value="sale_agreed">Sale agreed</option>
          </select>
        </label>
        <label>
          Sort listings
          <select value={sort} onChange={(e) => setSort(e.target.value)}>
            <option value="reference">Case reference</option>
            <option value="price_asc">Lowest intake price</option>
            <option value="price_desc">Highest intake price</option>
          </select>
        </label>
        <button disabled={busy}>Search portfolio</button>
      </form>
      {busy && <p role="status">Reading estate records…</p>}
      {error && <p role="alert">{error}</p>}
      {page && (
        <>
          <FastgenticRecordTable spec={spec} records={page.rows} />
          <p>{page.total} matching listings</p>
          <button
            disabled={busy || page.offset === 0}
            onClick={() => void browse(page.offset - 2, page.criteria)}
          >
            Previous listings
          </button>
          <button
            disabled={busy || page.offset + 2 >= page.total}
            onClick={() => void browse(page.offset + 2, page.criteria)}
          >
            Next listings
          </button>
        </>
      )}
    </section>
  );
}
