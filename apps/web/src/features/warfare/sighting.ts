export function utc(ms: number) {
  return new Date(ms).toISOString().slice(11, 19) + ' UTC'
}

export function sighting(ships: unknown, ship: unknown, homecoming: number) {
  const fleet =
    typeof ships === 'number' && (ship === 'Large Cargo' || ship === 'Recycler')
      ? ships + ' ' + ship + (ships === 1 ? '' : 's')
      : 'your fleet'
  return 'The Bell saw ' + fleet + ' due home at ' + utc(homecoming) + '.'
}

export function timing(impact: unknown, homecoming: number) {
  if (typeof impact !== 'number' || impact <= homecoming) return ''
  const seconds = (impact - homecoming) / 1000
  return (
    ' The Sons struck ' +
    seconds +
    (seconds === 1 ? ' second' : ' seconds') +
    ' later.'
  )
}
