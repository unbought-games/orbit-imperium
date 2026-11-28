export function sameMessageDay(a: number, b: number) {
  return new Date(a).toDateString() === new Date(b).toDateString()
}
export function messageDay(timestamp: number) {
  return new Date(timestamp).toLocaleDateString(undefined, {
    month: 'short',
    day: 'numeric',
    year: 'numeric',
  })
}
export function messageTime(timestamp: number) {
  return new Date(timestamp).toLocaleTimeString(undefined, {
    hour: 'numeric',
    minute: '2-digit',
  })
}

export function inboxTimestamp(timestamp: number, now: number) {
  if (sameMessageDay(timestamp, now)) return messageTime(timestamp)
  const date = new Date(timestamp)
  return date.getFullYear() === new Date(now).getFullYear()
    ? date.toLocaleDateString(undefined, { month: 'short', day: 'numeric' })
    : messageDay(timestamp)
}
