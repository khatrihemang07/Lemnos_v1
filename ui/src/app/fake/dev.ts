// The dev page: the screens on the pretend engine. ?mode=home|chat|quiet|away|empty|error|states
// &theme=dark|light &nav=rail
import { mount } from 'svelte';
import App from '../App.svelte';
import { FakeClient, type Mode } from './fake';

const q = new URLSearchParams(location.search);
const theme =
  q.get('theme') ??
  localStorage.getItem('lemnos-theme') ??
  (matchMedia('(prefers-color-scheme: light)').matches ? 'light' : 'dark');
document.documentElement.dataset.theme = theme;
if (q.has('nav')) localStorage.setItem('lemnos-nav', q.get('nav')!);

const phone = matchMedia('(max-width: 699px)').matches;
const client = new FakeClient((q.get('mode') as Mode) ?? 'home', phone ? 'android' : 'browser');
client.play();
mount(App, { target: document.getElementById('root')!, props: { client, phone } });
