import { z } from "zod";
import { dateNegotiatorSchema } from "./dates.js";
import { recordDetailSchema } from "./records.js";
import { taskActionsSchema } from "./actions.js";

export const presentationSchemas = {
  "DateNegotiator@1": z.toJSONSchema(dateNegotiatorSchema),
  "RecordDetail@1": z.toJSONSchema(recordDetailSchema),
  "TaskActions@1": z.toJSONSchema(taskActionsSchema),
};
