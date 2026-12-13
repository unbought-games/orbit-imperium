# S001 opening controls

Run `orbit` from the deployed season image in the operator environment with its existing `DATABASE_URL`. Use the configured Andromeda universe UUID. The inspected epoch identifies this campaign run. Migration 0083 starts empty. A server restart or a new epoch starts no beat by itself.

## Command orb clues

During the signal beat the command orb can pick up ten rotating transmissions about the edge of Galaxy 1. Each player has a 15-second listening window every six minutes, aligned to the server clock across devices. Busy or hidden screens can miss a transmission. The client reads opening status before displaying a clue. Reading the clue preserves first discovery. With reduced motion, the same text appears without the distortion.

Keep the opening-weekend rollouts quiet on Discord and the public website. Set `publish_news` to `"false"` on the controlled infra dispatch and verify the skipped news job. Skip command-orb release highlights. The clues and character transmissions are part of gameplay.

## Release a beat

Set `OPEN_AT` and `DAWN_AT` to the owner's approved RFC3339 instants, including the UTC offset. Keep those exact values with the release receipt for retry. Run these commands in the operator shell.

```sh
U=d0cc4915-5e59-4b1b-a223-df1e2048ef18
E=$(orbit opening status "$U" | jq -er '.epoch')
orbit opening prepare-tern "$U" "$E"
orbit opening schedule "$U" "$E" signal "${OPEN_AT:?set the approved opening instant}" "${DAWN_AT:?set the survey instant}"
orbit opening status "$U"
```

`prepare-tern` creates the dedicated crew account and playable empire once. The initial schedule contains only the first beat. The output includes the registered player UUID, current beat, configured deadlines, discovery and committed radio command. Before the release instant the beat is null. Afterward it is `signal`. A read of status preserves first discovery for the players. The worker checks for a pending dispatch every five seconds. If delivery is unavailable, it keeps the item pending for a later pass.

At the release of each dependent build, the owner can run its corresponding command with that release's approved instant. Repeating the same schedule is safe. A changed timestamp for a previously armed beat is rejected.

```sh
orbit opening schedule "$U" "$E" vigil "${VIGIL_AT:?set the approved instant}"
orbit opening status "$U"
```

```sh
orbit opening schedule "$U" "$E" salvage "${SALVAGE_AT:?set the approved instant}"
orbit opening status "$U"
```

For a disposable development universe, schedule the signal in the future and use `orbit opening rehearse "$U" "$E" "$AT"` to freeze the opening clock. Repeat with increasing instants to cross the configured boundaries. Ordinary game and fleet clocks continue independently. Andromeda rejects rehearsal time.

## Mini character pass

Each key grants correspondence access for one registered role, universe and live epoch. The recruiter becomes available after registration and its release. Generate the credential on the Mini. Register only its SHA-256 digest with the server. The same file can be used across restarts.

```sh
: "${KEY_FILE:?set the path for this character on the Mini}"
(
  umask 077
  set -Ce
  secret=$(openssl rand -hex 32)
  printf 's001_%s' "$secret" > "$KEY_FILE"
)
DIGEST=$(shasum -a 256 "$KEY_FILE" | cut -d' ' -f1)
```

Run the following command through the release operator shell using the digest from the Mini. Repeating it with the same digest preserves the credential. To rotate it, register a new digest. To stop a character's access, run `orbit opening revoke-key "$U" "$E" tern`.

```sh
orbit opening set-key "$U" "$E" tern "$DIGEST"
```

Run this shell function on the Mini with `ORBIT_ORIGIN` set to the approved HTTPS game origin, `U` set to the universe above and `KEY_FILE` selected for the character. It takes a JSON request on standard input. The credential stays out of the curl argument list.

```sh
character() {
  curl --fail-with-body --silent --show-error \
    --config /dev/fd/3 \
    -H 'Content-Type: application/json' --data-binary @- \
    "${ORBIT_ORIGIN:?}/v1/universes/${U:?}/opening/character" \
    3<<CREDENTIAL
header = "Authorization: Bearer $(cat "${KEY_FILE:?}")"
CREDENTIAL
}
printf '%s\n' '{"action":"inbox"}' | character
```

An empty `messages` array ends the pass. The oldest 50 outstanding items are returned. Take `CHANNEL` and `INBOUND` from one item’s `channel` and `id`. Mail and direct chat address the character by recipient. Global addresses Tern by name and the recruiter by “Sons” or “recruiter”. Reading returns the addressed message, recent conversation and any committed reply command.

```sh
jq -n --arg c "$CHANNEL" --arg i "$INBOUND" \
  '{action:"read",channel:$c,inbound:$i}' | character
```

When responding, set `REPLY` to the character's text. The server resolves sender and destination from the original message, enforces blocks, and commits the game message and handled record together. For an interrupted send, read that same inbound ID first. An existing `reply_command` confirms delivery. Otherwise retry the same text and inbound ID. The same key can never send as the other character.

```sh
jq -n --arg c "$CHANNEL" --arg i "$INBOUND" --arg body "$REPLY" \
  '{action:"reply",channel:$c,inbound:$i,body:$body}' | character
```

On a later wake the inbox omits handled items. The ordinary chat and mail command receipts retain the original audience and game history. The opening ledger retains the inbound ID, peer and command ID beyond the ordinary command admission window.
