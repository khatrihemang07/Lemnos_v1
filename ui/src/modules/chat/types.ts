// Generated from Rust by `make bindings`. Do not edit by hand.

export type Chat = {
	id: string,
	title: string,
};

/** `module_query` names, inputs and results. */
export type ChatQueries = {
	chats: { input: null; result: Chat[] };
};

/** `module_act` names and inputs. Each returns an `Outcome`. */
export type ChatActs = {
};

export const CONTRACT = "0da1a9723afe";
