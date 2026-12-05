export const gameplayBanMessage =
  'Your empire is under a gameplay ban. Try this action again after the ban ends.'

export function gameplayBanReport(operation: string) {
  return [
    'EMPIRE-GAMEPLAY-BAN',
    'Operation: ' + operation,
    'Condition: ActorBanned (the empire’s gameplay ban was active)',
    'Build: ' + (import.meta.env.ORBIT_CLIENT_BUILD || 'development'),
  ].join('\n')
}
