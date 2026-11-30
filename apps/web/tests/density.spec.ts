import {
  installReportReadReceipt,
  fixtureReportContext,
  fixtureReportPath,
} from './fixtures/game'
import { diagnosticScreenshot } from './fixtures/diagnostic-screenshot'
import {
  test,
  expect,
  type Locator,
  type Page,
  type Response,
} from './fixtures/test'
import type { components } from '../src/contracts'
import {
  refuseFixtureReads,
  routeWorld,
  installGameFixture,
  shellFixture,
  binding,
  body,
  id,
  resources,
} from './fixtures/game'
import {
  withBootstrapResponse,
  withReportResponse,
  withReportListResponse,
  withFixtureResponse,
} from './fixtures/responses'

type S = components['schemas']
const now = Date.now()
const destination = { galaxy: 1, system: 372, position: 10 }
const fleet: S['OwnMission4'] = {
  id: id(30),
  intent: {
    origin: body.id,
    destination: {
      type: 'Body',
      id: id(6),
      expected_kind: 'Planet',
      expected_owner: binding.player,
    },
    mission: 'Transport',
    ships: [{ owner: binding.player, ship_type: 'SmallCargo', count: '12' }],
    cargo: { metal: '100000000', crystal: '0', deuterium: '0' },
    speed_percent: 100,
  },
  origin: body.coordinates,
  destination,
  leg: 'Outbound',
  ships: [{ ship_type: 'SmallCargo', count: '12' }],
  cargo: resources,
  due_at: now + 180000,
  launched_at: now - 180000,
  duration_ms: 360000,
  paid_fuel: '1000000',
  can_recall: true,
}

async function firstViewport(page: Page, controls: Locator[]) {
  await expect.poll(() => page.evaluate(() => window.scrollY)).toBe(0)
  for (const control of controls) {
    await expect(control).toBeInViewport({ ratio: 1 })
    // Reserve space for the pinned mobile navigation as well as the browser edge.
    // A route reconciliation can replace the control after the visibility check.
    await expect
      .poll(async () => {
        const box = await control.boundingBox()
        return box ? box.y + box.height : Number.POSITIVE_INFINITY
      })
      .toBeLessThan(page.viewportSize()!.height - 80)
  }
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth),
  ).toBeLessThanOrEqual(page.viewportSize()!.width)
}

const viewportSizes = [
  { width: 1280, height: 800 },
  { width: 390, height: 844 },
  { width: 320, height: 740 },
] as const

async function checkFirstFold(page: Page, controls: Locator[]) {
  await firstViewport(page, controls)
  for (const viewport of viewportSizes) {
    const current = page.viewportSize()
    if (current?.width === viewport.width && current.height === viewport.height)
      continue
    await page.setViewportSize(viewport)
    await page.evaluate(() => window.scrollTo({ top: 0, behavior: 'instant' }))
    await firstViewport(page, controls)
  }
}
test(`fleet inventory leads the first viewport and traffic stays reachable across supported viewports`, async ({
  page,
}) => {
  await page.setViewportSize(viewportSizes[0])
  await page.clock.setFixedTime(now)
  await installGameFixture(page, {
    protocol: 4,
    missions: {
      fleets: [fleet],
      incoming: [],
      score_value_micro: '0',
      fleet_slots: '2',
    },
  })
  await withBootstrapResponse(page, () =>
    page.goto(`/u/andromeda/b/${body.id}/fleets`),
  )
  const recall = page.getByRole('button', {
    name: 'Review recall',
    exact: true,
  })
  await checkFirstFold(page, [
    page.getByRole('heading', { name: 'Fleets', level: 2, exact: true }),
    page.getByRole('button', { name: 'Empire', exact: true }),
    page.getByRole('link', { name: 'Dispatch Fleet' }),
  ])
  await diagnosticScreenshot(page, {
    path: `test-results/density-fleets-${page.viewportSize()!.width}.png`,
  })
  await recall.scrollIntoViewIfNeeded()
  await expect(recall).toBeInViewport({ ratio: 1 })
  await expect(page.getByText('Arrives in', { exact: true })).toBeInViewport()
  await page.getByRole('link', { name: /^View .* fleet$/ }).click()
  await checkFirstFold(page, [
    recall,
    page.getByRole('link', { name: 'All fleets' }),
  ])
  await expect(
    page.getByRole('navigation', { name: 'Fleet navigation' }),
  ).toHaveCount(0)
  await expect(
    page.getByRole('group', { name: 'Planet and resources' }),
  ).toBeVisible()
  const path = page
    .locator('details')
    .filter({ has: page.locator('summary', { hasText: 'Flight path' }) })
  await expect(path).not.toHaveAttribute('open')
  await diagnosticScreenshot(page, {
    path: `test-results/density-mission-${page.viewportSize()!.width}.png`,
  })
  await recall.click()
  await expect(
    page.getByRole('region', { name: 'Review recall' }),
  ).toContainText('Fuel is not refunded')
  await page.getByRole('button', { name: 'Keep mission' }).click()
  await path.locator('summary').click()
  const diagram = path.getByRole('figure', {
    name: 'Mission route schematic',
  })
  await expect(diagram).toBeVisible()
  for (const width of [1440, 390, 320]) {
    await page.setViewportSize({ width, height: 900 })
    expect(
      await page.evaluate(
        () => document.documentElement.scrollWidth <= innerWidth,
      ),
    ).toBe(true)
    await expect
      .poll(() =>
        diagram
          .locator('img')
          .evaluateAll(
            (images) =>
              images.length > 0 &&
              images.every(
                (image) =>
                  (image as HTMLImageElement).complete &&
                  (image as HTMLImageElement).naturalWidth > 0,
              ),
          ),
      )
      .toBe(true)
    for (const coordinate of ['[1:371:12]', '[1:372:10]']) {
      const label = diagram.getByText(coordinate, { exact: true })
      expect(
        await label.evaluate((node) => {
          const bounds = node.getBoundingClientRect(),
            stage = node.closest('figure')!.getBoundingClientRect()
          const text = document.createRange()
          text.selectNodeContents(node)
          return {
            contained:
              bounds.x >= stage.x &&
              bounds.right <= stage.right &&
              bounds.y >= stage.y &&
              bounds.bottom <= stage.bottom,
            lines: text.getClientRects().length,
          }
        }),
      ).toEqual({ contained: true, lines: 1 })
    }
  }
  await page.getByRole('link', { name: 'All fleets' }).click()
  await expect(
    page.getByRole('navigation', { name: 'Fleet navigation' }),
  ).toHaveCount(0)
})

test(`combat outcome and follow-up lead the first viewport across supported viewports`, async ({
  page,
}) => {
  const now = await page.evaluate(() =>
    new Date(2026, 5, 9, 15, 45, 12).getTime(),
  )
  await page.setViewportSize(viewportSizes[0])
  await page.clock.setFixedTime(now)
  const funding = {
    ...structuredClone(body),
    id: id(6),
    name: 'Second colony',
    coordinates: { galaxy: 1, system: 371, position: 13 },
    inventories: [
      { item: { kind: 'Ship', id: 'Recycler' } as const, count: '5' },
    ],
  }
  await installGameFixture(page, {
    bodies: [body, funding],
    sampledAt: now,
    protocol: 4,
    catalog: [
      {
        key: { kind: 'Ship', id: 'Recycler' },
        enabled: true,
        mobile: true,
        body_kinds: ['Planet'],
        requirements: [],
        ship_statistics: {
          combat: null,
          propulsion: {
            cargo_capacity: '20000',
            base_speed: '2000',
            fuel_consumption: '300',
            drive: 'CombustionDrive',
            impulse_upgrade: null,
          },
        },
      },
    ],
    extraCapabilities: ['Reports', 'Harvest'],
    missions: {
      fleets: [],
      incoming: [],
      score_value_micro: '0',
      fleet_slots: '1',
    },
  })
  const header: S['ReportHeader4'] = {
    id: id(62),
    kind: 'Combat',
    observed_at: now - 3600000,
    read: false,
    hidden: false,
  }
  await installReportReadReceipt(page, header)
  const payload: S['CombatPayload4'] = {
    kind: 'Combat',
    at: header.observed_at,
    target: destination,
    outcome: 'AttackerVictory',
    mission: 'Attack',
    return_at: now + 180000,
    participants: [
      {
        owner: binding.player,
        origin: { Fleet: id(30) },
        side: 'Attacker',
        units: [{ item: { kind: 'Ship', id: 'SmallCargo' }, count: '12' }],
        technology: [0, 0, 0],
      },
    ],
    rounds: [],
    survivors: [],
    gross_losses: [],
    recovered: [],
    debris: { metal: '0', crystal: '0', deuterium: '60000000000' },
    loot: resources,
  }
  await page.route(
    (url) =>
      [fixtureReportPath(), fixtureReportPath(header.id)].includes(
        url.pathname,
      ),
    async (route) => {
      const detail =
        new URL(route.request().url()).pathname === fixtureReportPath(header.id)
      const context = fixtureReportContext(
        route,
        detail ? header.id : undefined,
      )
      await route.fulfill({
        json: {
          protocol: 4,
          binding,
          request_id: context.request_id,
          viewer_revision: '1',
          sampled_at: now,
          as_of_ms: now,
          data: detail
            ? { header, payload }
            : {
                items: [header],
                has_more: false,
                next_cursor: null,
                as_of_ms: now,
              },
        },
      })
    },
  )
  const field = {
    type: 'Debris',
    coordinates: destination,
    field_identity: id(61),
  } as const
  await routeWorld(page, async (route) => {
    const { type, galaxy, system, context, selection, intent } = route
      .request()
      .postDataJSON()
    const respond = (
      data: S['GalaxySystem4'] | S['MissionDestination4'] | S['FleetEstimate4'],
    ) =>
      route.fulfill({
        json: {
          protocol: 4,
          ...context,
          viewer_revision: '1',
          sampled_at: now,
          as_of_ms: now,
          data,
        },
      })
    if (type === 'ResolveDestination' && selection.type === 'DebrisAt') {
      expect(selection.coordinates).toEqual(destination)
      return respond(field)
    }
    if (type === 'FleetEstimate' && intent.mission === 'Harvest') {
      expect(intent.origin).toBe(funding.id)
      const capacity = BigInt(intent.ships[0].count) * 20_000_000_000n
      return respond({
        intent,
        estimate: true,
        profile_hash: 'a'.repeat(64),
        duration_ms: 120000,
        fuel: '1000000',
        capacity: capacity.toString(),
        maximum_payload: (capacity - 1_000_000n).toString(),
      })
    }
    if (type !== 'Galaxy' || galaxy !== 1 || system !== 372)
      return route.fallback()
    const data: S['GalaxySystem4'] = {
      galaxy,
      system,
      observed_at: now,
      positions: Array.from({ length: 15 }, (_, i) => ({
        coordinates: { galaxy, system, position: i + 1 },
        body: null,
        debris:
          i + 1 === 10
            ? {
                field_identity: field.field_identity,
                metal: '0',
                crystal: '0',
                deuterium: '20001',
              }
            : null,
      })),
    }
    await respond(data)
  })
  await withReportResponse(page, header.id, () =>
    page.goto(`/u/andromeda/b/${funding.id}/reports/${header.id}`),
  )
  await checkFirstFold(page, [
    page.getByRole('heading', { name: 'Victory', exact: true }),
    page.getByRole('button', { name: 'Prepare harvest' }),
    page.getByRole('link', { name: 'Back to reports' }),
  ])
  await expect(
    page.getByRole('heading', { name: 'Dispatches from the frontier.' }),
  ).toHaveCount(0)
  const back = page.getByRole('link', { name: 'Back to reports' })
  await expect(back).toHaveText('')
  await expect(back.locator('svg.lucide-arrow-left')).toBeVisible()
  const options = page.getByRole('button', { name: 'Report options' })
  await options.click()
  const remove = page.getByRole('button', { name: 'Archive report' })
  await expect(remove).toBeVisible()
  await expect(remove.locator('svg.lucide-archive')).toBeVisible()
  const timestamp = page.getByRole('button', { name: 'Report time details' })
  await expect(timestamp).toHaveText('Jun 9, 2026 · 2:45 PM', {
    useInnerText: true,
  })
  await expect(timestamp.locator('time')).toHaveAttribute(
    'datetime',
    new Date(header.observed_at).toISOString(),
  )
  await timestamp.click()
  const fullTime = page.getByRole('dialog', {
    name: 'Report time',
    exact: true,
  })
  await expect(fullTime).toContainText('Jun 9, 2026')
  await expect(fullTime).toContainText('02:45:12 PM')
  await expect(fullTime).toContainText('1 hour ago')
  await expect(fullTime.locator('time')).toHaveAttribute(
    'datetime',
    new Date(header.observed_at).toISOString(),
  )
  await page.keyboard.press('Escape')
  await expect(fullTime).toHaveCount(0)
  // Escape deliberately suppresses hover until the pointer leaves the trigger.
  // Re-enter it to exercise hover opening, rather than moving in place.
  await page.mouse.move(0, 0)
  await timestamp.hover()
  await expect(fullTime).toBeVisible()
  await page.keyboard.press('Escape')
  const report = page.getByRole('region', { name: 'Report observation' })
  const actions = page.getByRole('button', { name: 'Prepare harvest' })
  const lootHeading = report.getByRole('heading', { name: 'Loot', exact: true })
  const debrisHeading = report.getByRole('heading', {
    name: 'Debris created',
    exact: true,
  })
  await expect(lootHeading).toBeVisible()
  await expect(debrisHeading).toBeVisible()
  // Changing shell width can also move the work area when the pinned header
  // finishes its ResizeObserver update. Read relative geometry in one layout.
  for (const viewport of viewportSizes) {
    await page.setViewportSize(viewport)
    const [harvest, outcome, resourceSection, loot, debris] =
      await page.evaluate(
        (els) =>
          els.map((el) => {
            const { x, y, width, height, right, bottom } =
              el.getBoundingClientRect()
            return { x, y, width, height, right, bottom }
          }),
        await Promise.all(
          [
            actions,
            report.locator(':scope > header'),
            lootHeading.locator('../..'),
            lootHeading.locator('..'),
            debrisHeading.locator('..'),
          ].map((el) => el.elementHandle()),
        ),
      )
    expect(harvest.y).toBeGreaterThanOrEqual(outcome.bottom)
    expect(harvest.y - outcome.bottom).toBeLessThan(30)
    expect(resourceSection.y - harvest.bottom).toBeGreaterThanOrEqual(16)
    if (viewport.width > 850) {
      expect(debris.y).toBe(loot.y)
      expect(debris.x - loot.right).toBeGreaterThanOrEqual(64)
    }
  }
  await diagnosticScreenshot(page, {
    path: `test-results/density-combat-${page.viewportSize()!.width}.png`,
  })
  const debrisPanel = page
    .getByRole('heading', { name: 'Debris created', exact: true })
    .locator('..')
  await expect(
    debrisPanel.getByRole('img', { name: 'Deuterium', exact: true }),
  ).toBeVisible()
  const worldQuery = (response: Response) =>
    response.request().method() === 'POST' &&
    new URL(response.url()).pathname ===
      `/v1/universes/${binding.universe}/world`
      ? response.request().postDataJSON()
      : null
  const harvestEstimate = (count: string) => (response: Response) => {
    const query = worldQuery(response)
    if (query?.type !== 'FleetEstimate') return false
    const { intent } = query
    return (
      intent.mission === 'Harvest' &&
      intent.origin === funding.id &&
      intent.destination.type === 'Debris' &&
      intent.destination.field_identity === field.field_identity &&
      intent.ships.length === 1 &&
      intent.ships[0].ship_type === 'Recycler' &&
      intent.ships[0].count === count
    )
  }
  const recyclers = page.getByLabel('Recycler · 5 available', { exact: true })
  await withFixtureResponse(page, harvestEstimate('2'), async () => {
    await withFixtureResponse(
      page,
      (response) => {
        const q = worldQuery(response)
        return q?.type === 'Galaxy' && q.galaxy === 1 && q.system === 372
      },
      () =>
        page
          .getByRole('button', { name: 'Prepare harvest', exact: true })
          .click(),
    )
    await expect(recyclers).toHaveValue('2')
    await expect(page.getByText('40,000 total capacity')).toBeVisible()
  })
  await expect(page).toHaveURL(
    (url) =>
      url.pathname === `/u/andromeda/b/${funding.id}/dispatch` &&
      url.searchParams.get('target') === 'debris',
  )
  await expect(page.getByRole('radio', { checked: true })).toHaveValue(
    'Harvest',
  )
  await expect(
    page.getByLabel('Destination coordinates', { exact: true }),
  ).toHaveValue('1:372:10')
  await withFixtureResponse(page, harvestEstimate('1'), async () => {
    await recyclers.fill('1')
    await expect(recyclers).toHaveValue('1')
    await expect(page.getByText('20,000 total capacity')).toBeVisible()
  })
  await withReportResponse(page, header.id, () =>
    page.goto(`/u/andromeda/b/${funding.id}/reports/${header.id}`),
  )
  await withReportListResponse(page, () =>
    page.getByRole('link', { name: 'Back to reports' }).click(),
  )
  await expect(page).toHaveURL(
    (url) => url.pathname === `/u/andromeda/b/${funding.id}/reports`,
  )
  await checkFirstFold(page, [
    page.getByRole('link', { name: 'Combat', exact: true }),
    page.getByRole('button', { name: 'Archive report' }),
  ])
})

test(`building choices remain visible without colony artwork across supported viewports`, async ({
  page,
}) => {
  refuseFixtureReads(page, { progression: ['Upgrade'] })
  await page.setViewportSize(viewportSizes[0])
  await installGameFixture(page, {
    bodies: [body],
    catalog: [
      {
        key: { kind: 'Building', id: 'MetalMine' },
        requirements: [],
        enabled: true,
        mobile: false,
        body_kinds: ['Planet'],
      },
    ],
  })
  await withBootstrapResponse(page, () =>
    page.goto(`/u/andromeda/b/${body.id}/resources`),
  )
  const tile = page.getByRole('link', {
    name: 'Upgrade Metal Mine',
    exact: true,
  })
  await checkFirstFold(page, [tile])
  await expect(
    page.getByRole('button', { name: 'Resource settings', exact: true }),
  ).toHaveCount(0)
  await expect(page.getByLabel('Planet energy')).toHaveCount(0)
  await expect(page.locator('main details')).toHaveCount(0)
  await expect(
    page.getByRole('heading', { name: 'Resources', level: 2 }),
  ).toHaveCount(0)
  await diagnosticScreenshot(page, {
    path: `test-results/density-resources-${page.viewportSize()!.width}.png`,
  })
})

for (const width of [390]) {
  test(`legacy fleet details retain navigation from Empire at ${width}px`, async ({
    page,
  }) => {
    await page.setViewportSize({ width, height: 844 })
    const legacyFleet: S['Fleet'] = {
      id: id(61),
      origin: body.id,
      target: id(60),
      status: 'Outbound',
      due_at: Date.now() + 120000,
      payload: resources,
      paid_fuel: '3000000',
      ships: [{ ship_type: 'SmallCargo', count: '2' }],
    }
    await shellFixture(page, {
      protocol: 2,
      extraCapabilities: ['Transport'],
      fleets: [legacyFleet, { ...legacyFleet, id: id(62) }],
      destinations: [
        { id: body.id, coordinates: body.coordinates, kind: 'Planet' },
        { id: id(60), coordinates: destination, kind: 'Planet' },
      ],
    })
    const movements = page.getByRole('region', {
      name: 'Fleet movements',
      exact: true,
    })
    await movements
      .getByRole('link', { name: 'View Transport outbound fleet' })
      .first()
      .click()
    const detailUrl = `/u/andromeda/b/${body.id}/fleets/${legacyFleet.id}`
    await expect(page).toHaveURL(detailUrl)
    await expect(
      page.getByRole('button', { name: 'Review recall', exact: true }),
    ).toHaveCount(1)
    const navigation = page.getByRole('navigation', {
      name: 'Main navigation',
    })
    await expect(navigation).toBeInViewport({ ratio: 1 })
    const allFleets = navigation.getByRole('link', {
      name: 'Fleets',
      exact: true,
    })
    await expect(allFleets).toHaveAttribute(
      'href',
      `/u/andromeda/b/${body.id}/fleets`,
    )
    await expect(
      navigation.getByRole('button', { name: 'Galaxy', exact: true }),
    ).toBeDisabled()
    await allFleets.click()
    await expect(page).toHaveURL(`/u/andromeda/b/${body.id}/fleets`)
    await expect(
      page.getByRole('button', { name: 'Review recall', exact: true }),
    ).toHaveCount(2)
    const checkTransport = async () => {
      await expect(
        page.getByRole('combobox', { name: 'Destination', exact: true }),
      ).toHaveValue(id(60))
      await expect(
        page.getByRole('button', { name: 'Calculate transport', exact: true }),
      ).toBeEnabled()
      await expect(
        page.getByRole('navigation', { name: 'Fleet navigation', exact: true }),
      ).toHaveCount(0)
      for (const screenWidth of [1280, 390]) {
        await page.setViewportSize({ width: screenWidth, height: 844 })
        expect(
          await page.evaluate(
            () => document.documentElement.scrollWidth <= innerWidth,
          ),
        ).toBe(true)
      }
    }
    await checkTransport()
    // A direct load also preserves navigation and the selected funding planet.
    await withBootstrapResponse(page, () => page.goto(detailUrl))
    await page
      .getByRole('link', { name: 'Dispatch Fleet', exact: true })
      .click()
    await expect(page).toHaveURL(`/u/andromeda/b/${body.id}/dispatch`)
    await expect(
      page.getByRole('heading', { name: 'Send a transport', exact: true }),
    ).toBeVisible()
    await expect(
      page.getByRole('combobox', { name: 'Selected body' }),
    ).toHaveAttribute('data-value', body.id)
    await expect(
      page.getByRole('link', { name: 'Back to fleets', exact: true }),
    ).toBeVisible()
    await expect(page.locator('main h1')).toBeVisible()
    await checkTransport()
  })
}
for (const width of [390]) {
  test(`fleet threats, visible routes and ticking countdowns at ${width}px`, async ({
    page,
  }) => {
    await page.setViewportSize({ width, height: 900 })
    await page.clock.pauseAt(now)
    const incoming = (
      mission: S['Mission4'],
      ships: S['IncomingShips4'],
      target = body.id,
    ): S['IncomingMission4'] => ({
      sender: id(99),
      origin: { galaxy: 1, system: 24, position: 6 },
      target,
      mission,
      ships,
      arrival_at: now + 454000,
    })
    await installGameFixture(page, {
      protocol: 4,
      sampledAt: now,
      playerNames: { [id(99)]: 'Commander Vega' },
      bodies: [{ ...body, name: 'Home' }],
      missions: {
        fleets: [
          {
            ...fleet,
            intent: { ...fleet.intent, mission: 'Attack' },
            due_at: now + 754000,
          },
          {
            ...fleet,
            id: id(31),
            intent: { ...fleet.intent, mission: 'Espionage' },
            leg: 'Returning',
            can_recall: false,
            due_at: now + 3661000,
          },
        ],
        incoming: [
          incoming('Attack', { visibility: 'Unknown' }),
          incoming('Espionage', { visibility: 'Total', total: '3' }),
          incoming('Transport', {
            visibility: 'Types',
            total: '8',
            types: ['SmallCargo', 'LargeCargo'],
          }),
          incoming('Deploy', {
            visibility: 'Exact',
            total: '2',
            ships: [{ ship_type: 'LightFighter', count: '2' }],
          }),
          incoming('Attack', { visibility: 'Unknown' }, id(98)),
        ],
        score_value_micro: '0',
        fleet_slots: '4',
      },
    })
    await withBootstrapResponse(page, () =>
      page.goto(`/u/andromeda/b/${body.id}/fleets`),
    )
    const attacks = page.getByRole('article', {
      name: 'Incoming attack fleet',
      exact: true,
    })
    const attack = attacks.first()
    const spy = page.getByRole('article', {
      name: 'Incoming espionage fleet',
      exact: true,
    })
    const transport = page.getByRole('article', {
      name: 'Incoming transport fleet',
      exact: true,
    })
    const deploy = page.getByRole('article', {
      name: 'Incoming deploy fleet',
      exact: true,
    })
    const outbound = page.getByRole('article', {
      name: 'Attack fleet',
      exact: true,
    })
    const returning = page.getByRole('article', {
      name: 'Espionage fleet',
      exact: true,
    })
    await expect(attack.getByRole('heading')).toHaveText(
      'Attack Incoming · Hostile',
    )
    await expect(spy.getByRole('heading')).toHaveText(
      'Espionage Incoming · Hostile',
    )
    await expect(outbound.getByRole('heading')).toHaveText('Attack Outbound')
    await expect(returning.getByRole('heading')).toHaveText(
      'Espionage Returning',
    )
    await expect(outbound).toContainText('12m 34s')
    await expect(returning).toContainText('Home in')
    await expect(returning).toContainText('1h 1m 1s')
    await expect(
      returning.getByRole('img', { name: /^Returning: .* ← / }),
    ).toBeVisible()
    await expect(attack).toContainText('From Commander Vega')
    for (const card of [attack, spy, transport, deploy, attacks.last()]) {
      await card
        .getByRole('button', { name: /^Incoming .* ship composition:/ })
        .click()
    }
    await expect(
      attack.getByRole('link', {
        name: 'View origin [1:24:6] in galaxy',
        exact: true,
      }),
    ).toBeVisible()
    await expect(
      attack.getByRole('link', {
        name: 'View destination [1:371:12] in galaxy',
        exact: true,
      }),
    ).toBeVisible()
    await expect(attacks.last()).toContainText('Unrevealed location')
    await expect(
      attacks.last().getByRole('link', { name: /View destination/ }),
    ).toHaveCount(0)
    await expect(attack).toContainText('Ship composition unknown')
    await expect(spy).toContainText('3 ships · Types unknown')
    await expect(transport).toContainText('8 ships · Small Cargo, Large Cargo')
    await expect(
      deploy
        .getByRole('list', { name: 'Ship composition' })
        .getByRole('listitem'),
    ).toHaveText(['Light Fighter 2'])
    await expect(attack).not.toContainText('Small Cargo')
    await expect(spy).not.toContainText('Espionage Probe')
    const danger = await page
      .locator('html')
      .evaluate((el) =>
        getComputedStyle(el).getPropertyValue('--danger').trim(),
      )
    // Resolve the theme token through the browser rather than hard-coding a palette.
    const color = await attack.evaluate((el, token) => {
      const swatch = document.createElement('span')
      swatch.style.color = token
      el.append(swatch)
      const result = getComputedStyle(swatch).color
      swatch.remove()
      return result
    }, danger)
    for (const hostile of [attack, spy]) {
      await expect(hostile.getByRole('heading')).toHaveCSS('color', color)
      await expect(hostile.getByRole('timer').locator('strong')).toHaveCSS(
        'color',
        color,
      )
    }
    for (const friendly of [transport, deploy, outbound, returning]) {
      await expect(friendly).not.toContainText('Hostile')
      await expect(friendly.getByRole('heading')).not.toHaveCSS('color', color)
    }
    for (const w of [320, 390, 1440]) {
      await page.setViewportSize({ width: w, height: 900 })
      expect(
        await page.evaluate(() => document.documentElement.scrollWidth),
      ).toBeLessThanOrEqual(w)
    }
    await page.setViewportSize({ width, height: 900 })
    await diagnosticScreenshot(page, {
      path: `test-results/fleet-threats-${width}.png`,
      fullPage: true,
    })
    await page.setViewportSize({ width: 390, height: 667 })
    await attack.scrollIntoViewIfNeeded()
    await expect(attack).toBeInViewport()
    const arrival = attack.getByRole('timer')
    const nav = await page
      .getByRole('navigation', { name: 'Main navigation', exact: true })
      .elementHandle()
    expect(
      await arrival.evaluate(
        (timer, dock) =>
          timer.getBoundingClientRect().bottom <
          dock.getBoundingClientRect().top,
        nav!,
      ),
    ).toBe(true)
    await nav!.dispose()
    await page.setViewportSize({ width, height: 844 })
    await attack.scrollIntoViewIfNeeded()
    await diagnosticScreenshot(page, {
      path: `test-results/fleet-threats-incoming-${width}.png`,
    })
    await expect(attack).toContainText('7m 34s')
    await page.clock.runFor(1000)
    await expect(attack).toContainText('7m 33s')
    await expect(outbound).toContainText('12m 33s')
    // A stale snapshot must not clear threats when the arrival estimate elapses.
    await page.route('*://*/v1/**/overview', (route) =>
      route.fulfill({ status: 503, json: { code: 'Unavailable' } }),
    )
    // The one-second step above verifies ticking. Jump to expiry without
    // replaying 7.5 minutes of animation frames and polling callbacks.
    await page.clock.fastForward(453000)
    await expect(attack).toContainText('Awaiting confirmation')
    await expect(attack.getByRole('heading')).toHaveText(
      'Attack Incoming · Hostile',
    )
    await expect(attack.getByRole('heading')).toHaveCSS('color', color)
    await page.unroute('*://*/v1/**/overview')
    await withBootstrapResponse(page, () =>
      page.goto(`/u/andromeda/b/${body.id}/overview`),
    )
    const board = page.getByRole('region', { name: 'Fleet movements' })
    await expect(board).toContainText('3 incoming hostile fleets detected')
    const spyFlight = board.getByRole('listitem').filter({
      has: page.getByRole('heading', { name: 'Incoming espionage · Hostile' }),
    })
    const ownFlight = board.getByRole('listitem').filter({
      has: page.getByRole('link', { name: 'View Attack outbound fleet' }),
    })
    await expect(spyFlight.getByRole('heading')).toHaveCSS('color', color)
    await expect(ownFlight.locator('svg').first()).not.toHaveCSS('color', color)
  })
}
