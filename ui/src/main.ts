import { mount } from 'svelte';
import { paintRemembered } from './app/lib/look';
import { macNative } from './app/lib/native';
import Root from './app/Root.svelte';
import { createClient } from './lib/client/client';
import { defaultTransport } from './lib/client/default';

paintRemembered();

async function start() {
  const transport = defaultTransport();
  const client = createClient(transport);
  const host = transport.host ?? false;
  // A menu and a folder dialog of the system's own are the Mac app's.
  const native =
    host && (await client.device().catch(() => null))?.platform === 'macos' ? macNative() : {};
  mount(Root, { target: document.getElementById('root')!, props: { client, host, native } });
}

void start();
