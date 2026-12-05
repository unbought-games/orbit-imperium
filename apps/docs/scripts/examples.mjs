// Each POST starts with the real binding and a fresh request ID from Authentication.
const upgrade = '{type:"Upgrade",body:$body,building:"MetalMine"}'
const exampleBodies = {
  reports:
    '{context:$context,kind:"Espionage",limit:20,cursor:null,include_hidden:true}',
  'report-share': '{context:$context,action:{type:"Status"}}',
  quotes: '{context:$context,request:' + upgrade + '}',
  'progression-options': '{context:$context,request:' + upgrade + '}',
  'progression-options-bulk': '{context:$context,requests:[' + upgrade + ']}',
  world: '{context:$context,type:"Galaxy",galaxy:1,system:1}',
  'player-profiles': '{context:$context,source:{type:"SelfAccount"}}',
  'combat-simulation':
    '{context:$context,inputs:{attacker:$side,defender:$side}}',
  'alliances-query': '{context:$context,query:{type:"Mine"}}',
  'social-query': '{context:$context,query:{type:"UnreadSummary"}}',
  arrival: '{context:$context,action:{type:"Load"}}',
  'alliances-media':
    '{context:$context,alliance:$alliance,action:{type:"List"}}',
  'player-preferences': '{context:$context}',
  'newspaper-query': '{context:$context,query:{type:"Inbox"}}',
  'chat-query': '{context:$context,query:{type:"Rooms"}}',
}

const id = '69db00bc-f36b-4945-8902-e119923dc83a'
const epoch = 'a29f0ae7-dd71-4ed7-81d2-a7c791b8951e'
const universe = '306be5f0-2666-49bb-91fa-70a07599e134'
const planet = '12d7743f-7c46-420c-a0f8-b3eefc033b01'
const at = 1796342400000
const coordinates = { galaxy: 1, system: 23, position: 6 }

// Selected fields shown on the page. The downloadable schema describes the whole response.
export const excerpts = {
  binding: {
    binding: { account: planet, player: id, universe, epoch },
    protocol: 4,
  },
  reports: {
    data: {
      items: [{ id, kind: 'Espionage', observed_at: at }],
      has_more: false,
      next_cursor: null,
    },
  },
  'report-detail': {
    data: {
      header: { id, kind: 'Espionage' },
      payload: {
        kind: 'Espionage',
        observed_at: at,
        fleet: { visibility: 'Unknown' },
      },
    },
  },
  'report-share': { token: null, options: null },
  overview: {
    protocol: 4,
    homeworld_id: planet,
    bodies: [{ id: planet, coordinates }],
  },
  players: {
    schema_version: 1,
    universe,
    epoch,
    sampled_at: at,
    next_refresh_at: at + 3600000,
    players: [
      {
        player_id: id,
        username: 'Nova',
        points: '12500',
        rank: 1,
        alliance: null,
      },
    ],
  },
  planets: {
    schema_version: 1,
    universe,
    epoch,
    sampled_at: at,
    next_refresh_at: at + 86400000,
    planets: [
      { planet_id: planet, name: 'Meridian', coordinates, owner_player_id: id },
    ],
  },
  quotes: {
    protocol: 4,
    request: { type: 'Upgrade', body: planet, building: 'MetalMine' },
  },
  settings: {
    protocol: 4,
    speed: 1,
    galaxies: 9,
    systems_per_galaxy: 499,
    positions_per_system: 15,
  },
  'command-receipt': { status: 'Committed', command_id: id },
  'progression-options': { protocol: 4, blockers: [] },
  'progression-options-bulk': {
    sampled_at: at,
    options: [
      { request: { type: 'Upgrade', body: planet, building: 'MetalMine' } },
    ],
  },
  world: { data: { galaxy: 1, system: 1, observed_at: at } },
  'player-profiles': { players: [{ player: id, username: 'Nova' }] },
  rankings: {
    sampled_at: at,
    players: [{ player: id, username: 'Nova', points: '12500', rank: 1 }],
  },
  'combat-simulation': { moons_enabled: true, loot_rules_enabled: true },
  'alliances-query': { alliance: null },
  'bot-status': { state: 'active', allowance_used: 3 },
  catalog: {
    catalog: [{ key: { kind: 'Building', id: 'MetalMine' }, enabled: true }],
  },
  'social-query': { unread_counts: { conversations: 0, reports: 2 } },
  arrival: { pending: false },
  'empire-profile': { username: 'Nova', owner: true, player: id },
  history: { universe_name: 'Andromeda', player: id },
  'alliance-presentation-catalog': { max_file_bytes: 1048576, max_count: 8 },
  'alliances-media': { media: [], max_count: 8 },
  'player-preferences': { preferences: { galaxy_probe_count: '3' } },
  'newspaper-query': { notices: [], unread: 0 },
  'chat-query': {
    rooms: [{ room: { type: 'Global' }, label: 'Global', unread: 0 }],
  },
  'api-keys': [{ id, name: 'Report archive', created_at: at }],
}

export function requestExample(method, path, slug, publicFeed) {
  const universePrefix = '/v1/universes/{universe}/'
  const parameters = [...path.matchAll(/\{([^}]+)\}/g)].map((match) => match[1])
  let instructions = ''
  const variables = {
    report: ['REPORT_ID', 'a report ID from the report list'],
    command_id: ['COMMAND_ID', 'an existing command ID'],
    symbol: ['SYMBOL', 'the installed insignia symbol'],
    version: [
      'VERSION',
      'the published version filename, including its .svg extension',
    ],
    player: ['PLAYER_ID', 'the player UUID'],
    id: ['EVENT_ID', 'the historical event UUID'],
    media: ['MEDIA_ID', 'the alliance media UUID'],
  }
  for (const param of parameters.filter((name) => name !== 'universe')) {
    const [variable, value] = variables[param]
    instructions += 'Set `' + variable + '` to ' + value + '. '
    path = path.replace('{' + param + '}', '$' + variable)
  }
  if (publicFeed) {
    return [
      'Set `ORBIT_ORIGIN` to the server origin, such as `https://orbitimperium.com`, and `UNIVERSE_ID` to its universe UUID.',
      'curl --fail-with-body --silent --show-error "$ORBIT_ORIGIN' +
        path.replace('{universe}', '$UNIVERSE_ID') +
        '"',
    ]
  }
  const scoped = path.startsWith(universePrefix)
  const target = scoped ? path.slice(universePrefix.length) : undefined
  let url = scoped
    ? '$ORBIT_UNIVERSE_API/' + target
    : '${ORBIT_UNIVERSE_API%/v1/universes/*}' +
      path.replaceAll('{universe}', '${ORBIT_UNIVERSE_API##*/}')
  if (method === 'post') {
    const body = exampleBodies[slug] ?? '$context'
    let options = ''
    if (body.includes('$body')) {
      instructions += 'Set `BODY_ID` to an owned body UUID. '
      options = ' --arg body "$BODY_ID"'
    } else if (body.includes('$alliance')) {
      instructions += 'Set `ALLIANCE_ID` to your alliance UUID. '
      options = ' --arg alliance "$ALLIANCE_ID"'
    } else if (body.includes('$side')) {
      options =
        ' --argjson side \'{"technology":[0,0,0],"units":[{"item":{"kind":"Ship","id":"LightFighter"},"count":10}]}\''
    }
    const command =
      body === '$context'
        ? 'orbit_context'
        : 'jq -n --argjson context "$(orbit_context)"' +
          options +
          " \\\n  '" +
          body +
          "'"
    if (scoped)
      return [instructions, command + ' | orbit_post "' + target + '"']
    return [
      instructions,
      command +
        ' | curl --fail-with-body --silent --show-error --data-binary @- -H "Content-Type: application/json" -H "Authorization: Bearer $ORBIT_API_KEY" "' +
        url +
        '"',
    ]
  }
  if (method !== 'get')
    throw new Error('Missing request example for ' + method + ' ' + path)
  if (slug === 'binding') url += '?request_id=$(uuidgen)'
  if (['command-receipt', 'updates'].includes(slug))
    url += '?epoch=$(jq -r .epoch <<<"$binding")'
  const output =
    {
      insignia: ' --output insignia.svg',
      'alliance-image': ' --output alliance-image',
      updates: ' --no-buffer',
    }[slug] ?? ''
  return [
    instructions,
    'curl --fail-with-body --silent --show-error' +
      output +
      ' \\\n  -H "Authorization: Bearer $ORBIT_API_KEY" \\\n  "' +
      url +
      '"',
  ]
}
