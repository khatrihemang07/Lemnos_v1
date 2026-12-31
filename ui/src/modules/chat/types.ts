// Generated from Rust by `make bindings`. Do not edit by hand.

export type ActivityFilter = "all" | "files" | "commands" | "web" | "trouble";

export type ActivityPage = {
	runs: RunRow[],
	counts: Partial<{ [key in ActivityFilter]: number }>,
	more: boolean,
};

export type ActivityQuery = {
	filter?: ActivityFilter | null,
	search?: string | null,
	before?: number | null,
};

export type Analysis = {
	usd?: number | null,
	previousUsd?: number | null,
	estimated: boolean,
	unpriced: number,
	days: Day[],
	harnesses: HarnessSummary[],
	failures: Failure[],
	longest: RunRow[],
};

export type Ask = {
	id: string,
	questions: Question[],
};

export type ChatRow = {
	id: string,
	title: string,
	state: ChatState,
	unread: boolean,
	pinned: boolean,
	archived: boolean,
	profile: string,
	harness: Harness,
	model?: string | null,
	chosen?: string | null,
	folder: string,
	latest: string,
	at: number,
	began?: number | null,
	step?: string | null,
	stepsWorking: number,
	queuePlace?: number | null,
	resetsAt?: number | null,
	reason?: string | null,
	open: boolean,
	running: number,
	asks?: Ask | null,
};

export type ChatState = "idle" | "queued" | "working" | "limited" | "waiting" | "failed" | "stopped" | "interrupted";

export type ChatView = {
	chat: ChatRow,
	rev: number,
	messages: Message[],
	runs: RunRow[],
	steps: Step[],
	older: boolean,
	more: boolean,
	olderMessages: boolean,
};

export type Choice = {
	label: string,
	description?: string | null,
};

export type Day = {
	day: string,
	byHarness: Partial<{ [key in Harness]: number | null }>,
	runs: number,
	runsBy: Partial<{ [key in Harness]: number }>,
	unpricedBy: Partial<{ [key in Harness]: number }>,
};

export type Failure = {
	reason: string,
	runs: number,
	last: string,
	byHarness: Partial<{ [key in Harness]: number }>,
};

export type FileChange = {
	path: string,
	added?: number | null,
	removed?: number | null,
	diff?: string | null,
};

export type Harness = "claude" | "codex" | "commandCode" | "address";

export type HarnessSummary = {
	harness: Harness,
	profile: string,
	runs: number,
	finished: number,
	medianMs?: number | null,
	usdPerRun?: number | null,
};

export type Link = {
	title: string,
	url: string,
};

export type Message = {
	id: string,
	rev: number,
	from: Sender,
	text: string,
	at: number,
	run?: string | null,
	harness?: Harness | null,
	state: MessageState,
	cut: boolean,
};

export type MessageState = "sent" | "writing" | "done";

export type Outcome = "working" | "done" | "failed" | "stopped" | "limited" | "interrupted";

export type Profile = {
	id: string,
	name: string,
	harness: Harness,
	models: string[],
	defaultModel?: string | null,
	isDefault: boolean,
};

export type Question = {
	question: string,
	header?: string | null,
	options: Choice[],
	multi: boolean,
};

export type RunRow = {
	id: string,
	chat: string,
	title: string,
	ask: string,
	why?: string | null,
	profile: string,
	harness: Harness,
	model?: string | null,
	outcome: Outcome,
	reason?: string | null,
	began: number,
	ended?: number | null,
	usage?: Usage | null,
	blocked: number,
	files: string[],
	steps: number,
};

export type RunView = {
	run: RunRow,
	answer: string,
	rev: number,
	steps: Step[],
	older: boolean,
	more: boolean,
};

export type Sender = "user" | "ai";

export type Skill = {
	name: string,
	description: string,
};

export type Step = {
	id: string,
	run: string,
	rev: number,
	began: number,
	ended?: number | null,
	trimmed: boolean,
	cut: boolean,
} & StepReport;

export type StepKind = "think" | "read" | "change" | "run" | "web" | "helper" | "plan" | "other";

export type StepReport = {
	key: string,
	parent?: string | null,
	kind: StepKind,
	label: string,
	state: StepState,
	command?: string | null,
	output?: string | null,
	exitCode?: number | null,
	files?: FileChange[] | null,
	links?: Link[] | null,
	thinking?: string | null,
	reason?: string | null,
};

export type StepState = "working" | "done" | "failed" | "blocked";

export type Usage = {
	input: number,
	cacheRead: number,
	cacheWrite: number,
	output: number,
	usd?: number | null,
	estimated: boolean,
};

/** `module_query` names, inputs and results. */
export type ChatQueries = {
	list: { input: { archived?: boolean }; result: ChatRow[] };
	chat: { input: { id: string; after?: number; before?: string }; result: ChatView };
	activity: { input: ActivityQuery; result: ActivityPage };
	run: { input: { id: string; after?: number; before?: string }; result: RunView };
	step: { input: { id: string }; result: Step };
	message: { input: { id: string }; result: Message };
	analysis: { input: { days: 7 | 30; harness?: Harness; day?: string }; result: Analysis };
	folders: { input: Record<string, never>; result: string[] };
	profiles: { input: Record<string, never>; result: Profile[] };
	skills: { input: { profile: string; folder?: string }; result: Skill[] | null };
	terminalCommand: { input: { chat: string }; result: string };
};

/** `module_act` names and inputs. Each returns an `Outcome`. */
export type ChatActs = {
	send: { input: { chat?: string; text: string; skill?: string; profile?: string; model?: string; folder?: string } };
	answer: { input: { chat: string; id: string; answers: string[][] } };
	close: { input: { chat: string } };
	stop: { input: { chat: string } };
	stopAll: { input: Record<string, never> };
	carryOn: { input: { chat: string } };
	giveTo: { input: { chat: string; profile: string; model?: string } };
	wait: { input: { chat: string } };
	cancelWait: { input: { chat: string } };
	rename: { input: { chat: string; title: string } };
	pin: { input: { chat: string; on: boolean } };
	archive: { input: { chat: string; on: boolean } };
	read: { input: { chat: string; on: boolean } };
	delete: { input: { chat: string } };
	deleteAll: { input: Record<string, never> };
	export: { input: Record<string, never> };
};

export const CONTRACT = "533378f24f37";
