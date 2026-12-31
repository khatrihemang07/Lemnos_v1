import type { BrowserAccess } from './engine';

const PROBLEMS: Record<Exclude<BrowserAccess['state'], 'ready'>, string> = {
  off: 'Browser access is off.',
  not_installed: 'Tailscale is not installed on this Mac. Install it here and on the other device.',
  signed_out: 'Tailscale is signed out on this Mac. Open it and sign in.',
  no_certificates:
    'Certificates are off for your Tailscale network. Turn them on in its DNS settings.',
  port_in_use: 'Something else uses the address Lemnos would use. Stop it, then try again.',
  failed: 'Browser access could not start. Check that Tailscale is running.',
};

export const browserProblem = (b: BrowserAccess) =>
  b.state === 'ready' && b.enabled
    ? null
    : PROBLEMS[b.enabled && b.state !== 'ready' ? b.state : 'off'];
