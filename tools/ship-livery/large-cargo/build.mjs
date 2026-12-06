import { readFile, writeFile } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'
import sharp from 'sharp'
import { build } from 'esbuild'

const here = new URL('./', import.meta.url)
const assets = new URL(
  '../../../art/orbit-base/ships/v1/large-cargo-freighter/orbit-base-large-cargo/v1/',
  here,
)
const bay = new URL(
  '../../../art/orbit-base/ships/v1/large-cargo-freighter/forward-bay/plates/',
  here,
)
const read64 = async (file) => (await readFile(file)).toString('base64')
const manifest = JSON.parse(await readFile(new URL('manifest.json', assets)))
const maps = {}
for (const [name, map] of Object.entries(manifest.maps))
  maps[name] = await read64(new URL(map.file, assets))
const plates = {}
for (const name of ['empty', 'cable-reel']) {
  plates[name] = {
    source: await read64(new URL(name + '.png', bay)),
    material: await read64(new URL(name + '-materials.png', bay)),
  }
}
const rear = new URL(
  '../../../art/orbit-base/ships/v1/large-cargo-freighter/cargo-bays/plates/',
  here,
)
const layout = JSON.parse(await readFile(new URL('layout.json', rear)))
const kit = {
  masks: {},
  sprites: {},
  footprint: await read64(new URL('footprint.png', rear)),
}
for (const id of Object.keys(layout.bays))
  kit.masks[id] = await read64(new URL(id + '-mask.png', rear))
for (const id of Object.keys(layout.sprites))
  kit.sprites[id] = await read64(new URL(id + '.png', rear))
for (const name of ['aft-far', 'aft-near', 'deck'])
  kit[name] = {
    source: await read64(new URL(name + '.png', rear)),
    material: await read64(new URL(name + '-materials.png', rear)),
  }
const starwing = new URL(
  '../../../crates/application/assets/insignias/forge-starwing.svg',
  here,
)
const symbol = (await readFile(starwing, 'utf8')).replace(
  'fill="white"',
  'fill="#172d43"',
)
const emblem = await sharp(Buffer.from(symbol))
  .resize(256, 276)
  .ensureAlpha()
  .png()
  .toBuffer()
const { outputFiles } = await build({
  entryPoints: [fileURLToPath(new URL('preview.mjs', here))],
  bundle: true,
  minify: true,
  write: false,
  format: 'iife',
})
const data = { manifest, maps, plates, kit, emblem: emblem.toString('base64') }
const html = (await readFile(new URL('preview.html', here), 'utf8'))
  .replace('/* DATA */', () => 'const embedded=' + JSON.stringify(data) + ';')
  .replace('/* APP */', () => outputFiles[0].text)
await writeFile(process.argv[2] || 'large-cargo.html', html)
