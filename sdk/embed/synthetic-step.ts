export type Step = {
  id?: string;
  stage?: number;
  updates?: Record<string, string>;
  decision?: {
    title: string;
    text: string;
    evidence?: string;
    choices: Array<{ label: string }>;
  };
  actor: string;
  title: string;
};
export type Simulation = {
  interactive?: {
    labels: Record<
      "start" | "progress" | "held" | "controller" | "participant",
      string
    >;
    people: Record<string, string>;
    agents: Record<string, string>;
    milestones: string[];
    updates: string[][];
    steps: Step[];
  };
  controller: string;
  notice: string;
  subject: string;
  caseId: string;
  firms: Record<string, string>;
  steps: Step[];
};
