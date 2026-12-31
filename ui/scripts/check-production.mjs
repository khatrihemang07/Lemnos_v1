// Builds production and fails if anything of the Sandbox is in it, or one of the screens is not.
import { execFileSync } from 'node:child_process';
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ui = fileURLToPath(new URL('..', import.meta.url));
// Fonts inlined against the policy, and words only the pretend engines' invented data holds.
const MARKERS = [
  'data:font',
  'Rename the Lisbon photos',
  'studio.example',
  'Sort the recipe folder',
  'Sort the seed list',
];
// Words only each screen holds: a build without one of them has lost that screen.
const SCREENS = {
  home: 'Find or ask anything',
  chat: 'What should we do?',
  activity: 'Files changed',
  analysis: 'Longest tasks',
  settings: 'Find a setting',
  pairing: 'Connect to your Mac',
};

execFileSync('pnpm', ['exec', 'vite', 'build'], { cwd: ui, stdio: 'inherit' });

const files = (dir) =>
  readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    return statSync(path).isDirectory() ? files(path) : [path];
  });

const built = files(join(ui, 'dist')).map((path) => ({ path, text: readFileSync(path, 'utf8') }));
const found = built.flatMap(({ path, text }) =>
  MARKERS.filter((m) => text.includes(m)).map((m) => `${path}: ${m}`),
);
// The dev page is served by `vite` and never built.
found.push(...built.filter((f) => f.path.endsWith('dev.html')).map((f) => f.path));
if (found.length) {
  console.error(`Sandbox content in the production build:\n${found.join('\n')}`);
  process.exit(1);
}
const scripts = built
  .filter((f) => f.path.endsWith('.js'))
  .map((f) => f.text)
  .join('\n');
const missing = Object.keys(SCREENS).filter((name) => !scripts.includes(SCREENS[name]));
if (missing.length) {
  console.error(`No screens in the production build for: ${missing.join(', ')}`);
  process.exit(1);
}
console.log('check-production: ok');
