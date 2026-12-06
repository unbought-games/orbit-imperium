// Publish the catalog and the bearer schemes supported by its decoded operations.
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';

const filename = 'contracts/openapi.json';
const spec = JSON.parse(readFileSync(filename, 'utf8'));
const { effects, groups, routes } = JSON.parse(
  execFileSync('cargo', ['run', '--quiet', '--locked', '-p', 'orbit-application', '--example', 'player_permission_catalog'], { encoding: 'utf8' }),
);
function acceptsReadOnlyKey(access) {
  const required = access.requires ?? access.public_or_player;
  if (required) return required.every(id => effects[id] === 'read');
  const group = access.cases ?? access.each;
  return group !== undefined && Object.values(groups[group]).some(acceptsReadOnlyKey);
}

for (const [path, item] of Object.entries(spec.paths)) {
  for (const method of ['get', 'post', 'put', 'patch', 'delete', 'options', 'head', 'trace']) {
    if (!item[method]) continue;
    const key = method.toUpperCase() + ' ' + path;
    if (!Object.hasOwn(routes, key)) throw new Error('Missing player permission classification for ' + key);
    item[method]['x-player-access'] = routes[key];
    const operation = item[method];
    if (acceptsReadOnlyKey(routes[key])) {
      const security = operation.security ?? spec.security ?? [];
      if (!security.some(scheme => Object.hasOwn(scheme, 'PlayerApiKey'))) {
        operation.security = [...security, { PlayerApiKey: [] }];
      }
    } else if (operation.security?.some(scheme => Object.hasOwn(scheme, 'PlayerApiKey'))) {
      operation.security = operation.security.filter(scheme => !Object.hasOwn(scheme, 'PlayerApiKey'));
    }
    delete routes[key];
  }
}
// Mounts outside the documented API (including service callbacks) also have an explicit disposition.
for (const [route, access] of Object.entries(routes)) {
  if (acceptsReadOnlyKey(access)) throw new Error('Document key-readable operation in OpenAPI for MCP coverage: ' + route);
}
spec['x-player-permission-catalog'] = { effects, groups, additionalRoutes: routes };
writeFileSync(filename, JSON.stringify(spec, null, 2) + '\n');
