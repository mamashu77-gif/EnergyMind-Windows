export type ToolTrace = {
  id: string;
  name: string;
  args: string;
  status: "running" | "done" | "error";
  output?: string;
  file?: string;
};

export type Message = {
  id: string;
  role: "user" | "assistant";
  content: string;
  tools: ToolTrace[];
  createdAt: number;
  seconds?: number;
  streaming?: boolean;
  error?: string;
};

export type Conversation = {
  id: string;
  title: string;
  updatedAt: number;
  messages: Message[];
};

export type Settings = {
  baseUrl: string;
  apiKey: string;
  model: string;
  larkCli: string;
  disabledSkills: string[];
  accessToken?: string;
  larkAppId?: string;
  larkAppSecret?: string;
  maxToolRounds?: number;
};

export type SkillInfo = {
  id: string;
  name: string;
  description: string;
  tools: string[];
  detail?: string;
  version?: string;
  source?: string;
  triggers?: string[];
};

export type ImportedSkill = {
  id: string;
  name: string;
  version: string;
  path: string;
  replaced: boolean;
};

export type GuardRequest = {
  id: string;
  toolName: string;
  toolLabel: string;
  args: Record<string, unknown>;
  argsPreview: string;
};

export type BudgetStatus = {
  streamId: string;
  toolCallsUsed: number;
  toolCallsLimit: number;
  timeElapsedSecs: number;
  timeLimitSecs: number;
  exceeded: boolean;
  exceededReason?: string | null;
};
