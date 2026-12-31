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
  },
});
if (q.get('mode') === 'away') fake.state.silent = false;
// ?models=40 gives Command Code a long list.
fake.state.models = Number(q.get('models') ?? 0);
if (q.get('notices') === 'denied') fake.notices.answer = 'denied';
if (q.get('notices') === 'denied')
  fake.notices.status = { on: true, permission: 'denied', restricted: false };
if (q.get('notices') === 'restricted')
  fake.notices.status = { on: true, permission: 'granted', restricted: true };
fake.chats.play();
Object.assign(window, { fake });
mount(Root, {
  target: document.getElementById('root')!,
  props: { client: createClient(fake.transport), host: fake.transport.host },
});
