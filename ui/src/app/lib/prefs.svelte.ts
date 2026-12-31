// The choices the frame follows where no session holds them: the dev page and the tests.
import type { CoreSettings } from '../settings/engine';
import type { Prefs } from './shell.svelte';

export function localPrefs(start: Partial<Prefs['settings']> = {}): Prefs {
  let settings = $state.raw<Prefs['settings']>({
    theme: 'dark',
    navigation: 'dock',
    askBeforeStop: false,
    openFirst: 'home',
    textSize: 'standard',
    ...start,
  });
  return {
    get settings() {
      return settings;
    },
    async set(patch: Partial<CoreSettings>) {
      settings = { ...settings, ...patch };
      if (patch.theme && patch.theme !== 'system')
        document.documentElement.dataset.theme = patch.theme;
    },
  };
}
