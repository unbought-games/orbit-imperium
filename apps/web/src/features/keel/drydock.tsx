import { useId } from 'react'
import { yardPlan, type Yard } from './model'
import styles from './yard.module.css'

const bays = Array.from({ length: 10 }, (_, i) => i)
const truss = Array.from(
  { length: 22 },
  (_, i) => 'l9 ' + (i % 2 ? 12 : -12),
).join(' ')
const rim = [
  '#0f202b',
  '#97adbb',
  '#fff1c6',
  '#bda17b',
  '#617482',
  '#243744',
  '#101820',
  '#48617a',
]
const bronze = ['#332425', '#e4b265', '#7e543d', '#30212a', '#674b31']

// One continuous pressure vessel. Each rib, berth, tank and relay is placed in
// the same frame of reference so the ship stays recognizable between shifts.
export function Drydock({ yard }: { yard: Yard }) {
  const id = useId()
  const { frame, cabins, engines, lit } = yardPlan(yard)
  const ark = yard.ark
  const ref = (tag: string) => 'url(#' + id + tag + ')'
  return (
    <figure className={styles.orbit}>
      <svg
        viewBox="0 0 540 250"
        role="img"
        aria-label={`Orbital drydock. ${frame} of 10 frame sections, ${cabins} of 10 habitat decks, ${engines} of 4 drives. Windows ${lit ? 'lit' : 'dark'}. ${ark?.offline ?? 0} relays offline.`}
      >
        <defs>
          {[rim, bronze].map((colors, i) => (
            <linearGradient key={i} id={id + i} x2="0" y2="1">
              {colors.map((color, j) => (
                <stop
                  key={color + j}
                  offset={j / (colors.length - 1)}
                  stopColor={color}
                />
              ))}
            </linearGradient>
          ))}
          <radialGradient id={id + 'arc'}>
            <stop stopColor="white" />
            <stop offset=".18" stopColor="#adf6ff" />
            <stop offset="1" stopColor="#2daaff" stopOpacity="0" />
          </radialGradient>
          <radialGradient id={id + 'field'}>
            <stop stopColor="#5cecff" stopOpacity="0" />
            <stop offset=".85" stopColor="#5cecff" stopOpacity=".05" />
            <stop offset="1" stopColor="#75eaff" stopOpacity=".36" />
          </radialGradient>
        </defs>
        {Array.from({ length: 78 }, (_, i) => (
          <circle
            key={i}
            cx={(i * 197) % 539}
            cy={(i * i * 73) % 249}
            r={i % 5 === 0 ? 1 : 0.55}
            fill="white"
            opacity={0.3 + (i % 6) * 0.1}
          />
        ))}
        <g transform="translate(274 125) rotate(-14)" strokeLinejoin="round">
          {[1, -1].map((side) => (
            <g key={side} transform={`scale(1 ${side})`}>
              <path
                d="M-215 51H202L170 66H-199Z"
                fill="#081420"
                stroke="#687e91"
              />
              <path
                d={'M-210 64' + truss + truss}
                fill="none"
                stroke="#586679"
                strokeWidth="2"
              />
              <path
                d="M-213 52H197"
                stroke="#dba65b"
                strokeWidth="2"
                strokeDasharray="48 4 2 5"
              />
              {[-184, -74, 43, 154].map((x) => (
                <g key={x} transform={`translate(${x} 0)`}>
                  <path
                    d="M-10 73V28L10 8V66Z"
                    fill={ref('1')}
                    stroke="#161922"
                  />
                  <path
                    d="M-8 68V41L6 23"
                    fill="none"
                    stroke="#f2d6a3"
                    strokeWidth="2"
                  />
                  <rect x="-15" y="52" width="29" height="10" fill={ref('0')} />
                  <circle cy="72" r="3" fill="#ffad52" />
                </g>
              ))}
            </g>
          ))}
          <path
            d="M-212 -8H172L234 0 172 9H-212Z"
            fill={ref('0')}
            stroke="#c8a877"
          />
          <path
            d="M-202 2H202"
            stroke="#121d27"
            strokeWidth="6"
            strokeDasharray="15 2"
          />
          {bays.map((i) => (
            <g key={i} transform={`translate(${i * 32 - 155} 0)`}>
              <ellipse
                rx="11"
                ry={i < frame ? 44 : 33}
                fill={i < frame ? '#1e2d39' : 'none'}
                stroke={i < frame ? '#ddbe89' : '#6e7f87'}
                strokeWidth={i < frame ? 5 : 1}
              />
              {i < frame && (
                <path
                  d="M-5 -29L16 -32 27 -19V18L17 32 -5 29Z"
                  fill={ref('0')}
                  stroke="#15212d"
                />
              )}
              {i < cabins && (
                <g>
                  <rect
                    x="-4"
                    y="-20"
                    width="30"
                    height="42"
                    rx="6"
                    fill={ref('0')}
                    stroke="#202831"
                  />
                  <path
                    d="M0 -13H24M2 13H24"
                    stroke="#283b49"
                    strokeWidth="4"
                  />
                  <path
                    d="M0 -13H24M2 13H24"
                    stroke={lit ? '#fff7ce' : '#657782'}
                    strokeWidth="2.6"
                    strokeDasharray="4 2"
                  />
                  <rect x="2" y="-6" width="22" height="11" fill={ref('1')} />
                  {lit && (
                    <ellipse
                      cx="12"
                      cy="-13"
                      rx="26"
                      ry="10"
                      fill={ref('arc')}
                      opacity=".55"
                    />
                  )}
                </g>
              )}
            </g>
          ))}
          {[0, 1, 2, 3].map((i) => (
            <g key={i}>
              <g transform={`translate(-180 ${i * 21 - 32})`}>
                <path
                  d="M-35 -10L22 -7 34 0 22 7 -35 10Z"
                  fill={i < engines ? ref('0') : '#121e2b'}
                  stroke="#506477"
                />
                <ellipse
                  cx="-35"
                  rx="5"
                  ry="10"
                  fill={i < engines ? '#87e6ff' : '#283339'}
                />
                {i < engines && (
                  <ellipse cx="-38" rx="26" ry="12" fill={ref('arc')} />
                )}
              </g>
              {i < (ark?.tanks ?? 0) && (
                <rect
                  x={i * 51 - 126}
                  y="24"
                  rx="7"
                  width="46"
                  height="14"
                  fill={ref('1')}
                  stroke="#70c0c2"
                />
              )}
              {i < (ark?.shields ?? 0) && (
                <ellipse
                  cx={158 + i * 8}
                  rx="18"
                  ry={50 - i * 4}
                  fill={ref('field')}
                  stroke="#92edff"
                  strokeWidth="2"
                />
              )}
            </g>
          ))}
          {ark?.complete && (
            <path
              d="M144 -31L184 -20 218 0 184 20 144 31Q171 0 144 -31"
              fill={ref('0')}
              stroke="#ffe6ac"
            />
          )}
          {[0, 1, 2].map((i) => (
            <g key={i} transform={`translate(${i * 97 - 98} -28)`}>
              <path d="M-9 6L0 -24 10 6" fill={ref('1')} />
              {i < (ark?.offline ?? 0) ? (
                <path
                  d="M-8 -21L6 -9 -7 2 8 17 -6 31"
                  stroke="#f66d42"
                  strokeWidth="5"
                  fill="none"
                />
              ) : (
                <circle cy="-23" r="3" fill="#9eeaff" />
              )}
            </g>
          ))}
          {!ark?.complete && (
            <g
              className={styles.weld}
              transform={`translate(${Math.min(frame, 9) * 32 - 154} 14)`}
            >
              <circle r="26" fill={ref('arc')} />
              <path d="M-26 0H26M0 -13V13" stroke="white" />
            </g>
          )}
        </g>
      </svg>
      <figcaption>
        {lit ? 'Habitat lit' : frame + '/10 frame sections'} · {engines}/4
        drives ·{' '}
        {ark?.offline
          ? ark.offline + ' relays offline'
          : (ark?.shields ?? 0) + '/4 shields'}
      </figcaption>
    </figure>
  )
}
