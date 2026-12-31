/**
 * Test modules, which stand in for the app's: between them they use what the shell gives a module.
 */
import type { UiModule } from '../../lib/modules/types';
import { errands } from './errands';
import { ledger } from './ledger';
import { post } from './post';

export const testModules: UiModule[] = [post, errands, ledger];
