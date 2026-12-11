import {
  executionGraphSchema,
  traceTimelineSchema,
  artifactInspectorSchema,
  protocolInspectorSchema,
  metricsSummarySchema,
} from "./explorer.js";
import { executionDetailSchema } from "./inspection.js";
import { auditTimelineSchema, statusSummarySchema } from "./audit.js";
import { documentEditorSchema } from "./editor.js";
import { chatSchema, executionStatusSchema } from "./assistant.js";
import { approvalPanelSchema } from "./approval.js";
import { notificationListSchema } from "./notifications.js";
import { offerComparisonSchema } from "./comparison.js";
import { riskAssessmentSchema, evidencePanelSchema } from "./evidence.js";
import { humanTaskInboxSchema, taskDetailSchema } from "./tasks.js";
import { dynamicFormSchema } from "./form.js";
import { fileUploadSchema } from "./upload.js";
import { financialBreakdownSchema } from "./finance.js";
import { z } from "zod";
import { dateNegotiatorSchema } from "./dates.js";
import { recordDetailSchema } from "./records.js";
import { taskActionsSchema } from "./actions.js";

import { processTimelineSchema, milestoneSummarySchema } from "./timeline.js";
import { recordTableSchema } from "./table.js";
import {
  documentComparisonSchema,
  documentVersionHistorySchema,
  documentViewerSchema,
} from "./documents.js";
export const presentationSchemas = {
  "ExecutionGraph@1": z.toJSONSchema(executionGraphSchema),
  "TraceTimeline@1": z.toJSONSchema(traceTimelineSchema),
  "ArtifactInspector@1": z.toJSONSchema(artifactInspectorSchema),
  "ProtocolInspector@1": z.toJSONSchema(protocolInspectorSchema),
  "MetricsSummary@1": z.toJSONSchema(metricsSummarySchema),
  "ExecutionDetail@1": z.toJSONSchema(executionDetailSchema),
  "AuditTimeline@1": z.toJSONSchema(auditTimelineSchema),
  "StatusSummary@1": z.toJSONSchema(statusSummarySchema),
  "DocumentEditor@1": z.toJSONSchema(documentEditorSchema),
  "AgentChat@1": z.toJSONSchema(chatSchema),
  "ExecutionStatus@1": z.toJSONSchema(executionStatusSchema),
  "ApprovalPanel@1": z.toJSONSchema(approvalPanelSchema),
  "NotificationList@1": z.toJSONSchema(notificationListSchema),
  "OfferComparison@1": z.toJSONSchema(offerComparisonSchema),
  "EvidencePanel@1": z.toJSONSchema(evidencePanelSchema),
  "RiskAssessment@1": z.toJSONSchema(riskAssessmentSchema),
  "HumanTaskInbox@1": z.toJSONSchema(humanTaskInboxSchema),
  "TaskDetail@1": z.toJSONSchema(taskDetailSchema),
  "MilestoneSummary@1": z.toJSONSchema(milestoneSummarySchema),
  "DynamicForm@1": z.toJSONSchema(dynamicFormSchema),
  "FileUpload@1": z.toJSONSchema(fileUploadSchema),
  "FinancialBreakdown@1": z.toJSONSchema(financialBreakdownSchema),
  "DocumentComparison@1": z.toJSONSchema(documentComparisonSchema),
  "DocumentVersionHistory@1": z.toJSONSchema(documentVersionHistorySchema),
  "DocumentViewer@1": z.toJSONSchema(documentViewerSchema),
  "RecordTable@1": z.toJSONSchema(recordTableSchema),
  "ProcessTimeline@1": z.toJSONSchema(processTimelineSchema),
  "DateNegotiator@1": z.toJSONSchema(dateNegotiatorSchema),
  "RecordDetail@1": z.toJSONSchema(recordDetailSchema),
  "TaskActions@1": z.toJSONSchema(taskActionsSchema),
};
