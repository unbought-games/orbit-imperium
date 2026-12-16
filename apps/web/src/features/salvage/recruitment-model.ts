import type { Briefing } from './actions'

export function enlistment(
  story: Pick<
    NonNullable<Briefing['recruitment']>,
    'membership' | 'invitation'
  >,
) {
  if (story.membership === 'sons') {
    return {
      title: 'Orders from Vigil',
      member: true,
      invited: false,
      declined: false,
    }
  }
  const declined = story.invitation === 'declined'
  const invited =
    story.invitation === 'salvage' || story.invitation === 'battle'
  return {
    title: invited
      ? 'Fly with the Sons?'
      : declined
        ? 'Chart the crossing'
        : 'A human claim',
    member: false,
    declined,
    invited,
  }
}
