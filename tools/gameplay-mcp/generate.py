"""Export FastMCP's tool definitions and V1 dispatch metadata for the Orbit binary."""

import argparse
import asyncio
import json

import httpx2
from server import CONTRACT, create_server, read_contract

DESTINATION = (
    CONTRACT.parents[1] / "crates/transport-http/src/gameplay_mcp/catalog.json"
)
PLACEHOLDER = "00000000-0000-4000-8000-000000000000"


async def generate():
    spec = json.loads(CONTRACT.read_text())
    catalog = read_contract(spec, PLACEHOLDER)
    async with httpx2.AsyncClient(base_url="http://localhost") as client:
        server = await create_server(client, PLACEHOLDER)
        tools = {t.name: t for t in await server.list_tools()}
    routes = []
    for path, methods in catalog["paths"].items():
        for method, op in methods.items():
            name = op["operationId"]
            tool = tools.pop(name)
            route = path.replace(PLACEHOLDER, "{universe}")
            body = (
                op.get("requestBody", {})
                .get("content", {})
                .get("application/json", {})
                .get("schema", {})
            )
            schema = spec["components"]["schemas"].get(
                body.get("$ref", "").split("/")[-1], body
            )
            props = schema.get("properties", {})
            context = (
                "flat"
                if "binding" in props
                else "nested"
                if "context" in props
                else "none"
            )
            routes.append(
                {
                    "tool": {
                        "name": name,
                        "description": tool.description,
                        "inputSchema": tool.parameters,
                        "annotations": {"readOnlyHint": True},
                    },
                    "method": method.upper(),
                    "path": route,
                    "context": context,
                    "query": [
                        p["name"] for p in op["parameters"] if p["in"] == "query"
                    ],
                }
            )
    covered = {(r["method"].lower(), r["path"]) for r in routes}
    for path, item in spec["paths"].items():
        for method, op in item.items():
            if not isinstance(op, dict) or not any(
                "PlayerApiKey" in scheme for scheme in op.get("security", [])
            ):
                continue
            if (method, path) not in covered and not op.get("x-mcp-exclude"):
                raise ValueError(
                    f"Map {method.upper()} {path} to MCP or document its x-mcp-exclude reason."
                )
    if tools:
        raise ValueError(f"Generated tools without V1 dispatch routes: {sorted(tools)}")
    return (
        json.dumps(
            sorted(routes, key=lambda x: x["tool"]["name"]), indent=2, sort_keys=True
        )
        + "\n"
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    content = asyncio.run(generate())
    if args.check:
        if content != DESTINATION.read_text():
            raise SystemExit("Gameplay MCP catalog is stale. Run npm run contracts.")
    else:
        DESTINATION.write_text(content)
