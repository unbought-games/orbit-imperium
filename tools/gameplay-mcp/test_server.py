import json
import unittest
from uuid import UUID

import httpx2
from fastmcp import Client
from server import connection, create_server

UNIVERSE = "00000000-0000-4000-8000-000000000001"
REPORT = "00000000-0000-4000-8000-000000000002"
BINDING = {field: UNIVERSE for field in ("account", "player", "universe", "epoch")}


class GameplayTools(unittest.IsolatedAsyncioTestCase):
    async def test_report_detail_uses_bound_identity_and_propagates_a_revoked_key(self):
        authorized = True
        requests = []

        def orbit(request):
            requests.append(request)
            self.assertEqual(request.headers["Authorization"], "Bearer orbit_key_test")
            if not authorized:
                return httpx2.Response(401)
            if request.url.path.endswith("/binding"):
                UUID(request.url.params["request_id"])
                return httpx2.Response(200, json={"binding": BINDING})
            self.assertEqual(
                request.url.path, f"/v1/universes/{UNIVERSE}/reports/{REPORT}"
            )
            body = json.loads(request.content)
            self.assertEqual(body["binding"], BINDING)
            UUID(body["request_id"])
            return httpx2.Response(200, json={"data": {"header": {"id": REPORT}}})

        async with (
            httpx2.AsyncClient(
                base_url="https://orbit.example",
                headers={"Authorization": "Bearer orbit_key_test"},
                transport=httpx2.MockTransport(orbit),
            ) as http,
            Client(await create_server(http, UNIVERSE)) as client,
        ):
            tools = {tool.name: tool for tool in await client.list_tools()}
            self.assertEqual(
                set(tools["reports_detail"].input_schema["properties"]), {"report"}
            )
            self.assertIn("api_keys_list", tools)
            self.assertNotIn("reports_mark_read", tools)
            self.assertNotIn("api_keys_create", tools)
            result = await client.call_tool("reports_detail", {"report": REPORT})
            self.assertEqual(result.structured_content["data"]["header"]["id"], REPORT)
            authorized = False
            denied = await client.call_tool(
                "reports_detail", {"report": REPORT}, raise_on_error=False
            )
            self.assertTrue(denied.is_error)
            self.assertEqual([r.method for r in requests], ["GET", "POST", "GET"])

    def test_native_token_is_rejected_before_connecting(self):
        with self.assertRaisesRegex(ValueError, "empire API key"):
            connection(
                f"https://orbit.example/v1/universes/{UNIVERSE}", "orbit_native_test"
            )
