export function instant(ms: number) {
  const iso = new Date(ms).toISOString()
  return (
    new Intl.DateTimeFormat('en-US', {
      month: 'short',
      day: 'numeric',
      timeZone: 'UTC',
    }).format(ms) +
    ' · ' +
    iso.slice(11, 19) +
    ' UTC'
  )
}

export function coverage(
  now: number,
  duration: number,
  hours: number,
  impact: number,
) {
  const arrival = now + duration
  const leaves = arrival + hours * 3600000
  return {
    deadline: impact - duration,
    arrival,
    leaves,
    late: arrival >= impact,
    covers: arrival < impact && leaves > impact,
  }
}
