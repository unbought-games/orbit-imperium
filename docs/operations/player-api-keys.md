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

## Connect an MCP client

Orbit includes a read-only stdio MCP server for clients that can launch a local process. Each process uses the empire API key and universe API URL supplied by its owner. The adapter generates its tools from the checkout’s V1 OpenAPI contract at startup. Use a checkout matching your Orbit server.

From the repository root, install the adapter in a virtual environment with Python 3.12:

```sh
python3.12 -m venv tools/gameplay-mcp/.venv
tools/gameplay-mcp/.venv/bin/python -m pip install -r tools/gameplay-mcp/requirements.txt
```

Configure your MCP client with the absolute path to that environment’s Python as the command and the absolute path to `tools/gameplay-mcp/server.py` as its only argument. Supply `ORBIT_API_KEY` and `ORBIT_UNIVERSE_API` in the process environment using your client’s secret settings. Use HTTPS for remote games. Local playgrounds also support loopback HTTP.

Try asking “Find my latest visible espionage report, open it, and tell me what resources it observed.” The adapter supplies request IDs and looks up the current empire binding for calls that require it. Orbit applies the key’s live access policy and player visibility checks to each request.

This first version publishes JSON reads with a single permission or an entirely read-only group and an object-shaped request. Some operations share a tool, such as alliance queries. Mixed read/write routes, top-level request unions such as world queries, bot-only status, and event streams are outside this first tool set. Run `make test-gameplay-mcp` to check the adapter.

## Key management in V1

Paths below are relative to the universe API URL. Browser writes use the existing Origin and CSRF checks. A signed-in native player can use the same endpoints with the native session bearer.

| Method and path | Credential | Result |
| --- | --- | --- |
| GET `/api-keys` | Player session or authorized read credential | List this empire’s active key IDs, names and creation times |
| POST `/api-keys` | Player session | Send `{"name":"Report reader"}` to receive metadata and the one-time secret |
| PATCH `/api-keys/{id}` | Player session | Send a new name and receive updated metadata |
| DELETE `/api-keys/{id}` | Player session | Revoke one key, returning 204 |

Names are limited to 80 characters. If issuance succeeds but the response is lost, list the keys, revoke the unused entry and create a replacement. Key names and IDs cannot authenticate a request. See the supported operation mappings in the [permission catalog](../architecture/player-api-permissions.md).
