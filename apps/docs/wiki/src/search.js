import { matchTitles, normalize } from './search-model.mjs'
const dialog = document.querySelector('dialog')
const q = dialog.querySelector('input')
const results = dialog.querySelector('.results')
const index = JSON.parse(dialog.dataset.index)
let engine,
  revision = 0

function link(url, title, section) {
  const a = document.createElement('a')
  a.href = url
  a.textContent = section || title
  if (section) {
    const small = document.createElement('small')
    small.textContent = title
    a.prepend(small)
  }
  a.onclick = () => dialog.close()
  return a
}
async function update() {
  const current = ++revision
  const query = normalize(q.value)
  const problem = dialog.querySelector('.searchProblem')
  problem.hidden = true
  const hits = new Map()
  const add = (url, title, section) => {
    if (!hits.has(url) && hits.size < 12)
      hits.set(url, link(url, title, section))
  }
  results.replaceChildren()
  dialog.scrollTop = 0
  const render = () => {
    if (!results.children.length) results.replaceChildren()
    for (const link of hits.values())
      if (!link.isConnected) results.append(link)
  }
  if (!query) {
    for (const [url, title] of index)
      if (
        url.startsWith('/wiki/getting-started/') ||
        url.endsWith('/fleet-saving/')
      )
        add(url, title)
    render()
    return
  }
  const { titles, expanded } = matchTitles(index, query)
  for (const [url, title] of titles) add(url, title)
  render()
  if (!hits.size) results.textContent = 'Searching…'
  try {
    const path = '/wiki/pagefind/pagefind.js'
    engine ??= import(/* @vite-ignore */ path).then(async (module) => {
      await module.options({ baseUrl: '/wiki/' })
      return module
    })
    const search = await engine
    if (revision !== current) return
    const response = await search.search(expanded)
    if (revision !== current) return
    const pages = await Promise.all(
      response.results.slice(0, 8).map((r) => r.data()),
    )
    if (revision !== current) return
    for (const page of pages) {
      if (
        hits.has(page.url) ||
        page.url === '/wiki/' ||
        !page.url.match(/^\/wiki\/[^/]+\/[^/]+\//)
      )
        continue
      const section = page.sub_results?.find(
        (s) => s.url.includes('#') && s.title !== page.meta.title,
      )
      add(section?.url ?? page.url, page.meta.title, section?.title)
    }
    render()
    if (!hits.size)
      results.textContent =
        'No matches. Try a ship name, a mission or a shorter phrase.'
  } catch {
    if (revision !== current) return
    engine = undefined
    render()
    problem.hidden = false
  }
}
function openSearch() {
  q.value = ''
  update()
  dialog.showModal()
  q.focus()
}
document.querySelector('#find').onclick = openSearch
dialog.querySelector('#close').onclick = () => dialog.close()
q.oninput = update
document.addEventListener('keydown', (e) => {
  if (e.key === '/' && !dialog.open) {
    e.preventDefault()
    openSearch()
  } else if (dialog.open && e.target === q && e.key === 'Enter') {
    e.preventDefault()
    results.querySelector('a')?.click()
  }
})
dialog.onclick = (e) => {
  if (e.target === dialog) dialog.close()
}
