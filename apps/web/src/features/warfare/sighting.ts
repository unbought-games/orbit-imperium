export function sighting(ships: unknown, ship: unknown) {
  const fleet =
    typeof ships === 'number' && (ship === 'Large Cargo' || ship === 'Recycler')
      ? ships + ' ' + ship + (ships === 1 ? '' : 's')
      : 'your fleet'
  return 'The Bell saw ' + fleet + ' due home'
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
