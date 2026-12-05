# Player API keys

Open **Settings → API keys** in the desired universe. Name the key for the app that will use it, select **Create key**, then copy the secret and the universe API URL. Orbit displays the secret once. Each empire can have up to 20 active keys. A key works until revoked or its empire membership ends. To rotate a key, create a replacement, switch the app to it, then revoke the old key.

Send the secret in the HTTP `Authorization: Bearer` header. For example, with `ORBIT_API_KEY` set to your secret and `ORBIT_UNIVERSE_API` set to the URL shown at creation, these commands discover the current binding and read your empire’s espionage reports:

```sh
binding=$(curl --fail --silent --show-error \
  -H "Authorization: Bearer $ORBIT_API_KEY" \
  "$ORBIT_UNIVERSE_API/binding?request_id=$(uuidgen)" | jq -e '.binding')

jq -n --argjson binding "$binding" --arg request_id "$(uuidgen)" \
  '{context:{binding:$binding,request_id:$request_id},kind:"Espionage",limit:20,include_hidden:false}' |
  curl --fail --silent --show-error \
    -H "Authorization: Bearer $ORBIT_API_KEY" \
    -H 'Content-Type: application/json' --data-binary @- "$ORBIT_UNIVERSE_API/reports"
```

A key can read the operations allowed by both its own grant and the current universe policy. Existing visibility and participation rules apply. Marking reports as read and launching a probe are writes. Both return 403 even in a universe that enables programmatic writes. A revoked or invalid key returns 401 on authenticated gameplay endpoints.

## Key management in V1

Paths below are relative to the universe API URL. Browser writes use the existing Origin and CSRF checks. A signed-in native player can use the same endpoints with the native session bearer.

| Method and path | Credential | Result |
| --- | --- | --- |
| GET `/api-keys` | Player session or authorized read credential | List this empire’s active key IDs, names and creation times |
| POST `/api-keys` | Player session | Send `{"name":"Report reader"}` to receive metadata and the one-time secret |
| PATCH `/api-keys/{id}` | Player session | Send a new name and receive updated metadata |
| DELETE `/api-keys/{id}` | Player session | Revoke one key, returning 204 |

Names are limited to 80 characters. If issuance succeeds but the response is lost, list the keys, revoke the unused entry and create a replacement. Key names and IDs cannot authenticate a request. See the supported operation mappings in the [permission catalog](../architecture/player-api-permissions.md).
