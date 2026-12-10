import { z } from "zod";
import { dateNegotiatorSchema } from "./dates.js";
import { recordDetailSchema } from "./records.js";
import { taskActionsSchema } from "./actions.js";

import { processTimelineSchema } from "./timeline.js";
import { recordTableSchema } from "./table.js";
export const presentationSchemas = {
  "RecordTable@1": z.toJSONSchema(recordTableSchema),
  "ProcessTimeline@1": z.toJSONSchema(processTimelineSchema),
  "DateNegotiator@1": z.toJSONSchema(dateNegotiatorSchema),
  "RecordDetail@1": z.toJSONSchema(recordDetailSchema),
  "TaskActions@1": z.toJSONSchema(taskActionsSchema),
};
