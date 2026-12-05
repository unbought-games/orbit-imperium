# Run Orbit Local in Simulator

Open `apps/ios/Orbit.xcodeproj` in Xcode. **Orbit Local** connects to `http://127.0.0.1:48180` and stores its session under a separate app identifier. **Orbit** connects to `https://orbitimperium.com` and uses the official account flow. Choose Orbit Local for the steps below. Loopback inside Simulator reaches the Mac. On a physical phone, loopback reaches that phone.

The Simulator uses the same Orbit and Unbought Games Accounts services as the web client. Orbit needs PostgreSQL 16. Accounts needs its own PostgreSQL 17.7 instance for identity refresh. Keep the Accounts signing and encryption keys, the OAuth secret and both database volumes across restarts.

## Prepare the local services

Use disposable Orbit and Accounts checkouts. Install their pinned dependencies with `npm ci` in each checkout. The example uses the paths and loopback addresses below. Run the exports in each terminal or save them in a private shell file.

```sh
export ORBIT_ROOT="$PWD"                        # run from the Orbit checkout
export ACCOUNTS_ROOT=/path/to/accounts
export IOS_STATE="$HOME/Library/Application Support/Orbit Local"
mkdir -p -m 700 "$IOS_STATE"
(umask 077; set -C; openssl rand -hex 32 > "$IOS_STATE/client-secret") # once
export ORBIT_OIDC_CLIENT_SECRET="$(cat "$IOS_STATE/client-secret")"
export ORBIT_OIDC_CLIENT_ID=orbit-local
export ORBIT_BIND=127.0.0.1:48180
export ORBIT_ORIGIN=http://127.0.0.1:48180
export ORBIT_AUTH_MODE=oidc
export ORBIT_ALLOW_INSECURE_HTTP=1
export ACCOUNTS_ORIGIN=http://127.0.0.1:48181
export ORBIT_OIDC_ISSUER="$ACCOUNTS_ORIGIN/api/auth"
export ORBIT_ACCOUNT_URL="$ACCOUNTS_ORIGIN/account"
export ORBIT_ASSETS="$ORBIT_ROOT/apps/web/dist"
export ACCOUNTS_DB_PORT=48185 ORBIT_DB_PUBLISHED_PORT=48183
```

Start the two database services using each repository's Compose file. The default database credentials below are local development values.

```sh
docker compose -f "$ORBIT_ROOT/compose.yaml" -p orbit-ios-local up -d --wait db
docker compose -f "$ACCOUNTS_ROOT/compose.yaml" -p orbit-ios-accounts up -d --wait db
```

In the Accounts terminal, generate local keys once in the disposable checkout. Reuse the existing `.local/dev.env` on subsequent starts. Register Orbit's canonical callback, logout and verification return with the Accounts operator, then run the local sign-in UI.

```sh
cd "$ACCOUNTS_ROOT"
test -f .local/dev.env || npm run dev:setup
export DATABASE_URL=postgresql://accounts:accounts@127.0.0.1:48185/accounts
export OIDC_CLIENTS="$(node -e '
const o = process.env.ORBIT_ORIGIN;
console.log(JSON.stringify([{
  clientId: process.env.ORBIT_OIDC_CLIENT_ID, secretEnv: "ORBIT_OIDC_CLIENT_SECRET",
  gameId: "orbit-imperium", gameName: "Orbit Imperium", name: "Orbit Imperium",
  redirectUris: [o + "/v1/auth/callback"],
  logoutUri: o + "/v1/auth/backchannel-logout",
  verificationReturnUri: o + "/v1/auth/login?verify=true"
}]))')"
node scripts/local.mjs npm run operator -- provision-clients
node scripts/local.mjs node node_modules/next/dist/bin/next dev apps/web --webpack -H 127.0.0.1 -p 48181
```

In the Orbit terminal, build the web assets and Rust server. Setup is repeatable and preserves a retained universe. This local world uses Andromeda's speed and topology and the checkout's bundled standard rules.

```sh
cd "$ORBIT_ROOT"
export DATABASE_URL=postgresql://orbit:orbit@127.0.0.1:48183/orbit
npm run build
cargo build --locked -p orbit-server
target/debug/orbit setup --name Andromeda --speed 5 \
  --galaxies 1 --systems-per-galaxy 100 --positions-per-system 15
target/debug/orbit serve
```

Open the local Orbit website, create a local Accounts identity and join Andromeda. In Simulator, run **Orbit Local**, then choose **Sign in with Unbought Games** and use the same identity. The web and native clients share this empire. To restart, start the two retained databases, run the Accounts `next dev` command again and run `orbit serve` with the same environment. Rebuild Orbit's assets and binary after changing code.

## Prepare a playable test empire

Run `target/debug/orbit world show` in the Orbit terminal to find your username and homeworld coordinates. Replace the examples with those returned by your server. Choose an empty nearby slot for the colony. The ordinary world-management CLI can prepare these fixtures while the local server runs.

```sh
target/debug/orbit world set resources 1:1:8 metal=2000000 crystal=1500000 deuterium=1000000 --user pilot
target/debug/orbit world set building 1:1:8 solarplant=18 metalmine=12 researchlab=8 shipyard=8 roboticsfactory=6 --user pilot
target/debug/orbit world set research pilot energytechnology=8 combustiondrive=8 computertechnology=12 astrophysics=8
target/debug/orbit world set ships 1:1:8 smallcargo=100 lightfighter=100 espionageprobe=30 --user pilot
target/debug/orbit world add planet --owner pilot --planet 1:1:9 --name Haven
```

Use Develop to place an upgrade and inspect the same queue on the web. Galaxy can quote a transport to the second planet. Fleets shows the outbound flight and its available recall action. For more fixture options, see the [world-management guide](../../docs/operations/world-management.md).
