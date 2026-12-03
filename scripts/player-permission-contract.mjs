// Regenerate only the permission extensions, leaving API request and response schemas intact.
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';

const filename = 'contracts/openapi.json';
const spec = JSON.parse(readFileSync(filename, 'utf8'));
const { effects, groups, routes } = JSON.parse(
  execFileSync('cargo', ['run', '--quiet', '--locked', '-p', 'orbit-application', '--example', 'player_permission_catalog'], { encoding: 'utf8' }),
);
for (const [path, item] of Object.entries(spec.paths)) {
  for (const method of ['get', 'post', 'put', 'patch', 'delete', 'options', 'head', 'trace']) {
    if (!item[method]) continue;
    const key = method.toUpperCase() + ' ' + path;
    if (!Object.hasOwn(routes, key)) throw new Error('Missing player permission classification for ' + key);
    item[method]['x-player-access'] = routes[key];
    delete routes[key];
  }
}
// Mounts outside the documented API (including service callbacks) also have an explicit disposition.
spec['x-player-permission-catalog'] = { effects, groups, additionalRoutes: routes };
writeFileSync(filename, JSON.stringify(spec, null, 2) + '\n');
