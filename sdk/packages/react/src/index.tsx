import { JSONUIProvider, Renderer } from "@json-render/react";
import { FastgenticRecordDetail } from "./records.js";
import { useAssistant, useWorkspace } from "./hooks.js";
import type { AgentInput } from "@fastgentic/client";
import { answerRegistry } from "./presentation.js";
export * from "./hooks.js";

const registry = answerRegistry;
export function FastgenticAssistant({
  request,
  label = "Ask",
  loadingLabel = "Working…",
  errorLabel = "Request failed",
}: {
  request: () => AgentInput;
  label?: string;
  loadingLabel?: string;
  errorLabel?: string;
}) {
  const { run, text, status } = useAssistant();
  const spec = {
    root: "answer",
    elements: { answer: { type: "Answer", props: { text }, children: [] } },
  };
  return (
    <section>
      <button
        type="button"
        disabled={status === "loading"}
        onClick={() => void run(request())}
      >
        {status === "loading" ? loadingLabel : label}
      </button>
      {status === "error" && <p role="alert">{errorLabel}</p>}
      <JSONUIProvider registry={registry}>
        <Renderer spec={spec} registry={registry} />
      </JSONUIProvider>
    </section>
  );
}

export function FastgenticWorkspace({
  application,
  capability,
  input,
  executionId,
  onExecution,
  recordSpec,
  restoreLabel = "Restore previous execution",
  label = "Submit",
  resumeLabel = "Resume",
  errorLabel = "Request failed",
}: {
  application: string;
  capability: string;
  input: unknown;
  executionId?: string;
  recordSpec?: unknown;
  onExecution?: (value: import("@fastgentic/client").Execution) => void;
  restoreLabel?: string;
  label?: string;
  resumeLabel?: string;
  errorLabel?: string;
}) {
  const { execution, busy, error, invoke, resume, restore } =
    useWorkspace(onExecution);
  let record: unknown = null;
  const showRecord =
    !error && recordSpec !== undefined && execution?.status === "completed";
  if (showRecord && execution.output_json) {
    try {
      record = JSON.parse(execution.output_json);
    } catch {
      // The catalogue supplies the accessible error view for malformed output.
    }
  }
  return (
    <section aria-label={label} aria-busy={busy}>
      <button
        type="button"
        disabled={busy}
        onClick={() => void invoke(application, capability, input)}
      >
        {label}
      </button>
      {executionId && !execution && (
        <button
          type="button"
          disabled={busy}
          onClick={() => void restore(executionId)}
        >
          {restoreLabel}
        </button>
      )}
      {execution?.status === "runnable" && (
        <button
          type="button"
          disabled={busy}
          onClick={() => void resume(execution.execution)}
        >
          {resumeLabel}
        </button>
      )}
      {(error || execution?.status === "failed") && (
        <p role="alert">{errorLabel}</p>
      )}
      {showRecord ? (
        <FastgenticRecordDetail spec={recordSpec} record={record} />
      ) : !error ? (
        <output aria-live="polite">
          {recordSpec === undefined
            ? (execution?.output_json ?? execution?.status)
            : execution?.status}
        </output>
      ) : null}
    </section>
  );
}
export { FastgenticRecordDetail, recordDetailSchema } from "./records.js";
export { FastgenticTaskActions, taskActionsSchema } from "./actions.js";
export { FastgenticDateNegotiator, dateNegotiatorSchema } from "./dates.js";
export {
  FastgenticProcessTimeline,
  FastgenticMilestoneSummary,
  milestoneSummarySchema,
  processTimelineSchema,
} from "./timeline.js";
export type { RecordRowNavigation, RecordBadge } from "./table.js";
export { RecordPagingContext, type RecordPage, FastgenticRecordTable, recordTableSchema } from "./table.js";
export {
  FastgenticDocumentComparison,
  FastgenticDocumentVersionHistory,
  FastgenticDocumentViewer,
  readTrackedChanges,
} from "./documents.js";
export {
  FastgenticFinancialBreakdown,
  financialBreakdownSchema,
} from "./finance.js";
export { FastgenticFileUpload, fileUploadSchema } from "./upload.js";
export { FastgenticDynamicForm, dynamicFormSchema } from "./form.js";
export { FastgenticHumanTaskInbox, FastgenticTaskDetail } from "./tasks.js";
export {
  FastgenticRiskAssessment,
  FastgenticEvidencePanel,
} from "./evidence.js";

export { FastgenticOfferComparison } from "./comparison.js";

export { FastgenticNotificationList } from "./notifications.js";

export { FastgenticApprovalPanel } from "./approval.js";

export { FastgenticAgentChat, FastgenticExecutionStatus } from "./assistant.js";

export { FastgenticDocumentEditor } from "./editor.js";

export { FastgenticAuditTimeline, FastgenticStatusSummary } from "./audit.js";
export {
  FastgenticExecutionDetail,
  FastgenticExecutionInspector,
  executionDetailSchema,
} from "./inspection.js";
export {
  FastgenticExecutionGraph,
  FastgenticTraceTimeline,
  FastgenticArtifactInspector,
  FastgenticProtocolInspector,
  FastgenticMetricsSummary,
} from "./explorer.js";

export {
  FastgenticSignedPresentation,
  updateSignedPresentation,
} from "./presentation.js";

export type { PresentationSource } from "./presentation-sources.js";

export { FastgenticWebchat, type FastgenticWebchatProps } from "./webchat.js";
export {FastgenticOperations} from "./operations.js";
export { FastgenticWorkInbox } from "./work-inbox.js";
export {FastgenticSchedules} from "./schedules.js";

export { actionSectionSchema, type ActionSectionOptions } from "./action-section.js";
