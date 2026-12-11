// Compile the same React catalogue used by the portal into signed, offline status text.
import { createRequire } from "node:module";
import {
  FastgenticStatusSummary,
  statusSummarySchema,
} from "../../sdk/packages/react/dist/audit.js";
const sdk = createRequire(new URL("../../sdk/package.json", import.meta.url));
const { createElement } = sdk("react");
const { renderToStaticMarkup } = sdk("react-dom/server");
export function giftStatusView() {
  const spec = statusSummarySchema.parse({
    component: "StatusSummary@1",
    title: "Gift declaration status",
    states: Object.entries({
      requested: "Declaration requested",
      proposed: "Awaiting buyer consent",
      approved: "Disclosure authorised",
      revoked: "Consent revoked",
      expired: "Consent expired",
      submitted: "Declaration submitted",
    }).map(([id, label]) => ({ id, label })),
  });
  return {
    component: spec.component,
    field: "state",
    title: spec.title,
    states: Object.fromEntries(
      spec.states.map(({ id }) => [
        id,
        renderToStaticMarkup(
          createElement(FastgenticStatusSummary, { spec, value: id }),
        ),
      ]),
    ),
  };
}
