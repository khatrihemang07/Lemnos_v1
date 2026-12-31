// The contract's Analysis, under the names this screen uses.
import type { Analysis, Client, Queries } from '../lib/contract';

export type { Analysis };
export type Day = Analysis['days'][number];
export type Failure = Analysis['failures'][number];

export const readAnalysis = (client: Client, input: Queries['analysis']['input']) =>
  client.query('analysis', input);
