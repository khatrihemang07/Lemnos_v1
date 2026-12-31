// What the contract grew on `chat-library` (days' run counts, failures by AI, one day alone),
// ahead of `lib/contract.ts`. Once that has them, these are the same types.
import type { Analysis as Base, Client, Harness } from '../lib/contract';

export type Day = Base['days'][number] & { runs: number };
export type Failure = Base['failures'][number] & { byHarness: Partial<Record<Harness, number>> };
export type Analysis = Omit<Base, 'days' | 'failures'> & { days: Day[]; failures: Failure[] };
export type AnalysisInput = { days: 7 | 30; harness?: Harness; day?: string };

export const readAnalysis = (client: Client, input: AnalysisInput) =>
  client.query('analysis', input) as Promise<Analysis>;
