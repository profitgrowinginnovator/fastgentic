import { useEffect, useRef, useState } from "react";
import { FastgenticError, type FastgenticClient } from "@fastgentic/client";
import { FastgenticSignedPresentation } from "@fastgentic/react";

// Local fixture metadata is public. Only a current server offer carries authority.
// This directory never uses another principal's bearer, output or resume route.
type Item = { id: string; execution?: string; amount: number };
type Row = { id: string; cells: string[] };
type Layout = {
  root: string;
  elements: Record<
    string,
    { props: { rows: Row[]; title: string; value: string } }
  >;
};
export type AssignmentDirectory = {
  actor: string;
  title: string;
  table: string;
  count: string;
  sum: string;
  prefix: string;
  list: Layout;
  detail: Layout;
  discovery?: { route: string; subscription: string };
  items: Item[];
};
type Offer = Item &
  Awaited<ReturnType<FastgenticClient["presentationActions"]>>;

export function AssignedInbox({
  client,
  directory,
  theme,
}: {
  client: FastgenticClient;
  directory: AssignmentDirectory;
  theme: "dark" | "light";
}) {
  const [offers, setOffers] = useState<Offer[]>();
  const [selected, select] = useState<string>();
  const [notice, report] = useState("");
  const [failure, fail] = useState("");
  const [generation, refresh] = useState(0);
  const [saving, setSaving] = useState(false);
  const active = useRef(false);
  const [lifetime] = useState(() => new AbortController());
  useEffect(() => () => lifetime.abort(), [lifetime]);

  useEffect(() => {
    const controller = new AbortController();
    const { signal } = controller;
    void (async () => {
      const open: Offer[] = [];
      if (directory.discovery) {
        const { route, subscription } = directory.discovery;
        const assigned = await client.assignedOffers(route, subscription, signal);
        const matched = new Set<string>();
        for (const offer of assigned) {
          const item = directory.items.find(row => row.id === offer.submitter);
          // This layout has exactly one row per submitter. Never silently
          // attach a decision to the wrong case or drop an additional wait.
          if (!item || matched.has(item.id)) throw new Error("Ambiguous assignment");
          matched.add(item.id);
          open.push({ ...item, ...offer });
        }
      } else {
        try {
          const offers = await client.presentationOffers(
            directory.items.map(item => item.execution!),
            signal,
          );
          const current = new Map(offers.map(offer => [offer.execution, offer]));
          for (const item of directory.items) {
            const offer = current.get(item.execution!);
            if (offer) open.push({ ...item, ...offer });
          }
        } catch (error) {
          // Older local gateways reject the plural request shape before dispatch.
          // Never retry a submission or reinterpret a failed batch as empty.
          if (!(error instanceof FastgenticError && error.status === 400)) throw error;
          for (const item of directory.items) {
            if (signal.aborted) return;
            try {
              const result = await client.presentationActions(item.execution!, signal);
              if (result.actions.length) open.push({ ...item, ...result });
            } catch (legacy) {
              if (!(legacy instanceof FastgenticError && legacy.status === 422)) throw legacy;
            }
          }
        }
      }
      if (!signal.aborted) setOffers(open);
    })().catch(() => {
      if (!signal.aborted)
        fail("Could not check assignments. Refresh to try again.");
    });
    return () => controller.abort();
  }, [client, directory, generation]);

  function reload() {
    select(undefined);
    fail("");
    setOffers(undefined);
    refresh((n) => n + 1);
  }

  const list = structuredClone(directory.list);
  const elements = list.elements;
  const table = elements[directory.table].props;
  const open = new Map(offers?.map((offer) => [offer.id, offer]));
  table.rows = table.rows.filter((row) => open.has(row.id));
  elements[directory.count].props.value = String(open.size);
  elements[directory.sum].props.value =
    directory.prefix +
    (offers ?? [])
      .reduce((total, entry) => total + entry.amount, 0)
      .toLocaleString("en-GB");

  const render = (row: Row, controlsOnly: boolean) => {
    const offer = open.get(row.id)!;
    const spec = structuredClone(directory.detail);
    spec.elements[spec.root].props.title = row.cells[0];
    return (
      <FastgenticSignedPresentation
        key={offer.execution + ":" + offer.revision}
        spec={spec}
        controlsOnly={controlsOnly}
        theme={theme}
        actions={offer.actions}
        onAction={async (reference, text) => {
          if (active.current || lifetime.signal.aborted) return;
          active.current = true;
          setSaving(true);
          report("");
          try {
            const receipt = await client.performPresentationAction(
              offer.execution,
              reference,
              lifetime.signal,
              text,
            );
            if (lifetime.signal.aborted) return;
            if (
              receipt.status !== "runnable" ||
              receipt.revision <= offer.revision
            )
              throw Error();
            report("Decision recorded · " + row.cells[0]);
            reload();
          } catch {
            if (!lifetime.signal.aborted) {
              setOffers(undefined);
              select(undefined);
              fail(
                "Decision unconfirmed. Refresh and check the request before trying again.",
              );
            }
          } finally {
            active.current = false;
            if (!lifetime.signal.aborted) setSaving(false);
          }
        }}
      />
    );
  };
  const current = table.rows.find((row) => row.id === selected);
  const navigation = new Map(
    table.rows.map((row) => [
      row.id,
      {
        label: row.cells[0],
        open: () => select(row.id),
        actions: render(row, true),
      },
    ]),
  );
  return (
    <section className="fg-work-inbox" aria-label={directory.title}>
      <div className="live-documents live-task-actions">
        {current && (
          <button disabled={saving} onClick={() => select(undefined)}>
            Back to list
          </button>
        )}
        <button
          data-refresh
          disabled={saving || (!offers && !failure)}
          onClick={() => {
            report("");
            reload();
          }}
        >
          Refresh requests
        </button>
      </div>
      {notice && <p role="status">{notice}</p>}
      {failure ? (
        <p role="alert">{failure}</p>
      ) : !offers ? (
        <p role="status">Checking assignments…</p>
      ) : !open.size ? (
        <p role="status">No pending requests.</p>
      ) : current ? (
        render(current, false)
      ) : (
        <FastgenticSignedPresentation
          theme={theme}
          spec={list}
          rowNavigation={navigation}
        />
      )}
    </section>
  );
}
