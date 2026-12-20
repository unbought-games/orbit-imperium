// Miniature ink silhouettes for the founding bylines. Other writers retain the
// inbox's usual monogram.
const cameos = new Map([
  [
    'Vera Wake',
    <>
      <path d="M5 31q1-5 4-6L6 24C11 16 4 5 16 4c6 0 8 4 8 8l-2 1 3 5-3 1q1 4-4 3l2 3 6 6H5Z" />
      <path
        fill="#58392f"
        d="M5 27C11 13 3 4 16 3c4 0 8 2 9 8l-5-4c0 3-4 4-5 8q-4-3-2 1l1 3-1 7-6 2 3-7Z"
      />
      <circle
        cx="21"
        cy="14"
        r="3.5"
        fill="none"
        stroke="#122331"
        strokeWidth="1.5"
      />
      <path d="M13 13h4M24 13h2" stroke="#122331" strokeWidth="1.5" />
    </>,
  ],
  [
    'Pip Bell',
    <>
      <path d="M5 31q1-5 8-7l-1-6-3-6c-1-7 13-12 14-1l-1 3 3 3-2 1-1 4-4 1 1 2 9 6Z" />
      <path
        fill="#844d30"
        d="M9 19q-5-3-2-7C3 9 7 6 9 6q0-5 6-3 4-4 6 1c6-1 7 6 2 7l-4-1-4 7-2-3q-3-1-2 3l2 2Z"
      />
    </>,
  ],
  [
    'Cass Vey',
    <>
      <path d="M4 31q1-4 9-7l-2-7q-6-14 10-11l2 6-1 2 3 4-2 1-2 4-4-1 2 3 9 6Z" />
      <path
        fill="#191f29"
        d="M12 22C9 17 5 12 7 8c2-5 6-3 10-6 8 0 11 5 5 8l-4-1-3 7-2-2q-3 0-1 3l2 1Z"
      />
      <path d="M9 10q4-5 11-5" fill="none" stroke="#887565" />
    </>,
  ],
  [
    'M. Vell',
    <>
      <path d="M4 32q1-6 5-8l2-4c-6-11 1-15 6-14l5 1 2 6-1 2 3 4h-2l-1 5h-5l2 3 8 5Z" />
      <path
        fill="#d5d5cf"
        d="M10 21C7 18 4 12 7 9L4 6c6 1 7-4 14-3q7 1 6 7l-5-2-2 7-3-1q-3 0-1 3l1 2Z"
      />
      <path d="m19 12 5 2" stroke="#3d312a" strokeWidth="2" />
    </>,
  ],
])

export function staffPortrait(byline: string) {
  const cameo = cameos.get(byline)
  if (!cameo) return null
  return (
    <svg
      width="30"
      height="30"
      viewBox="0 0 32 32"
      fill="#d7b48d"
      aria-hidden="true"
      style={{ borderRadius: '50%' }}
    >
      <circle cx="16" cy="16" r="16" fill="#38546a" />
      {cameo}
      <path fill="#0f2130" d="m1 32 4-5 7-4 5 6 2-4 7 3 4 4Z" />
    </svg>
  )
}
