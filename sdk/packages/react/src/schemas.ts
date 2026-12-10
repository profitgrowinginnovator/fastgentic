import { fileUploadSchema } from "./upload.js";
import { financialBreakdownSchema } from "./finance.js";
import { z } from "zod";
import { dateNegotiatorSchema } from "./dates.js";
import { recordDetailSchema } from "./records.js";
import { taskActionsSchema } from "./actions.js";

import { processTimelineSchema } from "./timeline.js";
import { recordTableSchema } from "./table.js";
import {
  documentComparisonSchema,
  documentVersionHistorySchema,
  documentViewerSchema,
} from "./documents.js";
export const presentationSchemas = {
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
