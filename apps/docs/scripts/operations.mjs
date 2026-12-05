// Editorial titles and examples for the player-facing slice of the wire contract.
// Permissions, paths, methods, parameters, response codes and fields come from OpenAPI.
export const operations = {
  binding: [
    'Discover your binding',
    'Find the account, player, universe and epoch to send with subsequent reads.',
  ],
  overview: [
    'Read your empire',
    'Read your owned bodies, fleets, research and queues in one empire snapshot.',
  ],
  reports: [
    'List reports',
    'Find reports visible to your empire. Each page contains report headers and a cursor for the next page.',
  ],
  'report-detail': [
    'Read a report',
    'Retrieve the full observation delivered to your empire, including the report header and its type-specific payload.',
  ],
  'report-share': [
    'Check report sharing',
    'Look up the sharing settings and existing link for one of your reports.',
  ],
  players: [
    'Download players',
    'Download the complete public roster with player IDs, names, points, ranks and alliances. A new snapshot is scheduled every UTC hour.',
  ],
  planets: [
    'Download planets',
    'Download the occupied planets in a universe, their coordinates and their observed owners. A new snapshot is scheduled daily at 00:00 UTC.',
  ],
  settings: [
    'Read universe settings',
    'Inspect the current settings of the universe in your binding.',
  ],
  catalog: [
    'Read the game catalog',
    'Look up the active universe catalog and its rules profile.',
  ],
  quotes: [
    'Get a progression quote',
    'Quote an upgrade, demolition, research project or manufacturing order. Legacy protocols also accept transport quotes. Use the world query for a modern fleet quote.',
  ],
  'command-receipt': [
    'Read a command receipt',
    'Look up the outcome of an existing command belonging to your empire and epoch.',
  ],
  'progression-options': [
    'Read progression options',
    'Check eligibility and costs for a construction, research or manufacturing choice.',
  ],
  'progression-options-bulk': [
    'Read several progression options',
    'Inspect multiple progression choices in one request. The key and universe policy must allow every item.',
  ],
  world: [
    'Query the universe',
    'Inspect a galaxy system, resolve a destination, or calculate a fleet or mission estimate.',
  ],
  updates: [
    'Stream empire updates',
    'Subscribe to recipient-scoped events. Use the event ID to resume the stream after a disconnect.',
  ],
  'player-profiles': [
    'Look up player identities',
    'Resolve player identities from an authorized view such as a galaxy system or a report.',
  ],
  rankings: [
    'Read the standings',
    'Read the universe standings from one observation, including player points and ranks.',
  ],
  'combat-simulation': [
    'Simulate combat',
    'Calculate a combat simulation using the supplied forces and the rules of the current universe.',
  ],
  'alliances-query': [
    'Look up alliances',
    'Browse the directory or inspect alliance information visible to your empire.',
  ],
  'bot-status': [
    'Read bot status',
    'Look up policy, eligibility and allowance for an identified machine player. The empire must qualify for bot participation.',
  ],
  'social-query': [
    'Read messages and contacts',
    'Read conversations, circulars, contacts or unread counts visible to the bound player.',
  ],
  arrival: [
    'Read arrival status',
    'Find out whether the bound empire still has its arrival scene to complete.',
  ],
  insignia: [
    'Download an insignia',
    'Retrieve the SVG for an installed insignia symbol and version. Catalog access rules apply to restricted media.',
  ],
  'empire-profile': [
    'Read an empire profile',
    'Read a published empire profile. The bound owner can also see their own private information.',
  ],
  history: [
    'Read a historical event',
    'Look up a historical event by its ID, subject to its publication and ownership settings.',
  ],
  'alliance-presentation-catalog': [
    'Read alliance presentation options',
    'Look up installed templates, symbols and presentation options available to the player.',
  ],
  'alliances-media': [
    'List alliance media',
    'Inspect the media library of an alliance the player is authorized to access.',
  ],
  'alliance-image': [
    'Download alliance media',
    'Fetch a published image or an alliance image visible to the bound player.',
  ],
  'player-preferences': [
    'Read player preferences',
    'Read saved preferences for the player in this universe. Send the request context on its own.',
  ],
  'newspaper-query': [
    'Read the press desk',
    'Read your press notices, article feedback or report preview in a universe with a newsroom.',
  ],
  'chat-query': [
    'Read chat rooms and history',
    'List visible rooms or read messages in an authorized room.',
  ],
  'api-keys': [
    'List API keys',
    'List names, IDs and creation times for the active keys belonging to your empire.',
  ],
}

const alternateSlugs = {
  'commands/{command_id}': 'command-receipt',
  'reports/{report}': 'report-detail',
  'reports/{report}/share': 'report-share',
  'media/insignias/{symbol}/{version}': 'insignia',
  'empire-profiles/{player}': 'empire-profile',
  'history/{id}': 'history',
  'alliance-media/{media}': 'alliance-image',
}

export function slugFor(path) {
  const relative = path.replace(
    /^\/v1\/(?:public\/)?(?:universes\/\{universe\}\/)?/,
    '',
  )
  return alternateSlugs[relative] ?? relative.replaceAll('/', '-')
}

export const reportFilters =
  'Use `Espionage`, `Combat`, or `Phalanx` for a single report kind. Start with a null cursor. For the next page, send `data.next_cursor` with the same filters. Fetch `data.items[].id` through the report detail endpoint.'

export function guideFor(slug, isPublic) {
  if (isPublic) return ['Build a universe tracker', 'guides/universe-tracker']
  if (['reports', 'report-detail', 'report-share'].includes(slug))
    return ['Build a local report archive', 'guides/reports']
  if (slug === 'overview')
    return ['Read your empire and planets', 'guides/empire']
  return ['Authenticate a player API key', 'authentication']
}
