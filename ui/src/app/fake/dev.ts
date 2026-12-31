// The dev page (/dev.html), served by `vite` alone: the whole interface on the pretend engine.
// ?mode=home|chat|quiet|away|empty|error|states &theme=dark|light &nav=rail &phone &pair=web|android
// &host for the Mac app, &notices=denied|restricted
import { mount } from 'svelte';
import { createClient } from '../../lib/client/client';
import { paintRemembered } from '../lib/look';
import Root from '../Root.svelte';
import type { Mode } from './fake';
import { fakeTransport } from './transport';

const q = new URLSearchParams(location.search);
paintRemembered();
const phone = q.has('phone') || matchMedia('(max-width: 699px)').matches;
const pair = q.get('pair');
const fake = fakeTransport({
  host: q.has('host'),
  mode: (q.get('mode') as Mode) ?? 'home',
  device: pair
    ? { platform: pair as 'web', role: 'none', canPair: true }
    : phone
      ? { platform: 'android', role: 'companion', engineName: 'Sam’s MacBook' }
      : {},
  settings: {
    theme: (q.get('theme') as 'light') ?? 'dark',
    navigation: (q.get('nav') as 'rail') ?? 'dock',
    textSize: (q.get('text') as 'large') ?? 'standard',
  },
});
if (q.get('mode') === 'away') fake.state.silent = false;
// ?models=40 gives Command Code a long list.
fake.state.models = Number(q.get('models') ?? 0);
if (q.get('notices') === 'denied') fake.notices.answer = 'denied';
if (q.get('notices') === 'denied')
  fake.notices.status = { on: true, permission: 'denied', restricted: false, exempt: false };
if (q.get('notices') === 'restricted')
  fake.notices.status = { on: true, permission: 'granted', restricted: true, exempt: false };
// &notices=asleep|exempt: on, with a pause noticed.
if (q.get('notices') === 'asleep' || q.get('notices') === 'exempt')
  fake.notices.status = {
    on: true,
    permission: 'granted',
    restricted: false,
    exempt: q.get('notices') === 'exempt',
    pausedSeconds: 720,
    pausedAt: new Date().setHours(14, 58),
  };
fake.chats.play();
Object.assign(window, { fake });
mount(Root, {
  target: document.getElementById('root')!,
  props: { client: createClient(fake.transport), host: fake.transport.host },
});
