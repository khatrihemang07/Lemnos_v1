import { describe, expect, it, vi } from 'vitest';
import { ApiError, createClient } from './client';
import { httpTransport, tauriTransport } from './transport';

const native = vi.hoisted(() => ({
  invoke: vi.fn(async (..._: unknown[]) => null),
  listen: vi.fn(async (..._: unknown[]) => () => {}),
}));
vi.mock('@tauri-apps/api/core', () => ({ invoke: native.invoke }));
vi.mock('@tauri-apps/api/event', () => ({ listen: native.listen }));

const idle = () => () => {};
const device = () => Promise.reject(new Error('not asked'));

describe('call', () => {
  it('sends the method and parameters and returns the result', async () => {
    const send = vi.fn(async () => ({ version: '1' }));
    const client = createClient({ send, subscribe: idle, device });

    await expect(client.call('engine_info', null)).resolves.toEqual({ version: '1' });
    expect(send).toHaveBeenCalledWith('engine_info', null);
  });

  it('turns an engine error into an ApiError with its code and message', async () => {
    const client = createClient({
      send: async () => {
        throw { code: 'validation', message: 'Enter a limit above zero.', details: null };
      },
      subscribe: idle,
      device,
    });

    const error = await client.call('home', null).catch((e: unknown) => e);
    expect(error).toBeInstanceOf(ApiError);
    expect(error).toMatchObject({ code: 'validation', message: 'Enter a limit above zero.' });
  });

  it('reports anything else as an unreachable engine', async () => {
    const client = createClient({
      send: async () => {
        throw new TypeError('Failed to fetch');
      },
      subscribe: idle,
      device,
    });

    await expect(client.call('home', null)).rejects.toMatchObject({
      code: 'unreachable',
      message: 'Could not reach the engine.',
    });
  });
});

describe('http transport', () => {
  const answer = (status: number, body: string) => async () => new Response(body, { status });

  it('posts to /call and reads the result', async () => {
    const fetcher = vi.fn(async () => new Response('{"message":"Done","undo":null}'));
    const transport = httpTransport(fetcher);

    await expect(transport.send('undo', { undo: { module: 'a', token: 't' } })).resolves.toEqual({
      message: 'Done',
      undo: null,
    });
    expect(fetcher).toHaveBeenCalledWith('/call', expect.objectContaining({ method: 'POST' }));
  });

  it('rejects with the engine error from a failed response', async () => {
    const transport = httpTransport(answer(400, '{"code":"not_found","message":"Gone."}'));
    await expect(createClient(transport).call('home', null)).rejects.toMatchObject({
      code: 'not_found',
      message: 'Gone.',
    });
  });

  it('treats a proxy failure as unreachable', async () => {
    const transport = httpTransport(answer(502, ''));
    await expect(createClient(transport).call('home', null)).rejects.toMatchObject({
      code: 'unreachable',
    });
  });

  it('signals a refresh when the window is focused', () => {
    const heard = vi.fn();
    const stop = httpTransport(answer(200, 'null')).subscribe(heard);
    window.dispatchEvent(new Event('focus'));
    stop();
    window.dispatchEvent(new Event('focus'));
    expect(heard).toHaveBeenCalledTimes(1);
  });
});

describe('the app’s notices', () => {
  it('asks by the names the app answers to, and listens to its events', async () => {
    const notices = createClient(tauriTransport()).notices!;
    await notices.status();
    await notices.status(true);
    notices.shown(null);
    await notices.opened();
    await notices.openSettings(true);
    expect(native.invoke.mock.calls).toEqual([
      ['notices', {}],
      ['notices', { on: true }],
      ['chat_shown', { chat: null }],
      ['opened_by_notice'],
      ['open_notice_settings', { background: true }],
    ]);
    const chats: string[] = [];
    const changed = vi.fn();
    const stops = [notices.onOpen((c) => chats.push(c)), notices.onChanged(changed)];
    const heard = (name: string) =>
      native.listen.mock.calls.find((c) => c[0] === name)![1] as (e: object) => void;
    heard('open-chat')({ payload: 'c7' });
    heard('notices-changed')({ payload: null });
    window.dispatchEvent(new Event('focus'));
    expect([chats, changed.mock.calls.length]).toEqual([['c7'], 2]);
    for (const stop of stops) stop();
    window.dispatchEvent(new Event('focus'));
    expect(changed).toHaveBeenCalledTimes(2);
  });

  it('are none where there is no app', () => {
    expect(createClient(httpTransport()).notices).toBeNull();
  });
});
