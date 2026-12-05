"""Generate a single-empire, stdio MCP server from Orbit's V1 contract."""

import asyncio
import json
import os
import re
from pathlib import Path
from urllib.parse import urlsplit
from uuid import UUID, uuid4

import httpx2
from fastmcp import FastMCP
from fastmcp.tools import Tool
from fastmcp.tools.tool_transform import ArgTransform, forward_raw
from mcp_types import ToolAnnotations

CONTRACT = Path(__file__).resolve().parents[2] / "contracts" / "openapi.json"
UNIVERSE_PATH = "/v1/universes/{universe}/"


def connection(api_url, key):
    url = urlsplit(api_url)
    base, separator, universe = url.path.rstrip("/").rpartition("/v1/universes/")
    local_http = url.scheme == "http" and url.hostname in {
        "localhost",
        "127.0.0.1",
        "::1",
    }
    if (
        not separator
        or not url.hostname
        or url.username is not None
        or url.query
        or url.fragment
        or not (url.scheme == "https" or local_http)
    ):
        raise ValueError(
            "Set ORBIT_UNIVERSE_API to the universe API URL shown in Settings."
        )
    if not key.startswith("orbit_key_"):
        raise ValueError("Set ORBIT_API_KEY to an empire API key from Settings.")
    return url._replace(path=base, query="", fragment="").geturl(), str(UUID(universe))


def read_tool_name(spec, path, operation):
    """Include JSON routes whose entire request has a delegated read classification."""
    if not path.startswith(UNIVERSE_PATH):
        return None
    if "application/json" not in operation["responses"].get("200", {}).get(
        "content", {}
    ):
        return None
    access = operation["x-player-access"]
    if not isinstance(access, dict):
        return None
    catalog = spec["x-player-permission-catalog"]

    def is_read(case):
        perms = (
            case["requires"]
            if isinstance(case, dict) and set(case) == {"requires"}
            else []
        )
        return bool(perms) and all(catalog["effects"].get(p) == "read" for p in perms)

    if is_read(access):
        permission = access["requires"][0]
        return permission.replace(".", "_")
    if set(access) == {"cases"}:
        group = catalog["groups"][access["cases"]]
        if group and all(is_read(case) for case in group.values()):
            return access["cases"]
    return None


def read_contract(spec, universe):
    paths = {}
    names = set()
    for path, methods in spec["paths"].items():
        for method, op in methods.items():
            if method not in {"get", "post", "patch", "put", "delete"} or op.get(
                "x-mcp-exclude"
            ):
                continue
            name = read_tool_name(spec, path, op)
            if not name:
                continue
            # FastMCP flattens object bodies. A top-level union needs variant tools.
            body = (
                op.get("requestBody", {})
                .get("content", {})
                .get("application/json", {})
                .get("schema")
            )
            if body:
                ref = body.get("$ref", "").rsplit("/", 1)[-1]
                if spec["components"]["schemas"].get(ref, body).get("type") != "object":
                    continue
            params = []
            for param in op.get("parameters", []):
                if "$ref" in param:
                    param = spec["components"]["parameters"][
                        param["$ref"].rsplit("/", 1)[-1]
                    ]
                if param["in"] == "cookie" or (
                    param["in"] == "header" and param.get("required")
                ):
                    raise ValueError(
                        f"Map required transport input on {method.upper()} {path}"
                    )
                if param["in"] != "header" and param["name"] != "universe":
                    params.append(param)
            if {p["name"] for p in params if p["in"] == "path"} != set(
                re.findall(r"{([^}]+)}", path)
            ) - {"universe"}:
                raise ValueError(
                    f"Declare all path parameters for {method.upper()} {path}"
                )
            name = op.get("x-mcp-name", name)
            if name in names:
                raise ValueError(
                    f"Set a distinct x-mcp-name for {method.upper()} {path}"
                )
            names.add(name)
            paths.setdefault(path.replace("{universe}", universe), {})[method] = {
                **op,
                "operationId": name,
                "parameters": params,
                "description": op.get("summary") or name.replace("_", " ").capitalize(),
            }
    # FastMCP's parser expects object-form JSON Schemas, including the empty set.
    schemas = {
        name: {"not": {}} if schema is False else schema
        for name, schema in spec["components"]["schemas"].items()
    }
    return {
        **spec,
        "paths": paths,
        "components": {**spec["components"], "schemas": schemas},
    }


def empire_tool(tool, http, universe):
    props = tool.parameters["properties"]
    internal = props.keys() & {"binding", "context", "request_id"}
    transforms = {name: ArgTransform(hide=True, default=None) for name in internal}
    defaults = {}
    if tool.name == "reports_list":
        defaults = {"cursor": None, "kind": None, "limit": 20, "include_hidden": False}
        transforms.update({k: ArgTransform(default=v) for k, v in defaults.items()})

    async def call(**arguments):
        if arguments.keys() - (props.keys() - internal):
            raise ValueError("Unexpected tool argument")
        args = {**defaults, **arguments}
        if "context" in internal or "binding" in internal:
            response = await http.get(
                f"/v1/universes/{universe}/binding", params={"request_id": str(uuid4())}
            )
            response.raise_for_status()
            context = {
                "binding": response.json()["binding"],
                "request_id": str(uuid4()),
            }
            if "context" in internal:
                args["context"] = context
            else:
                args.update(context)
        elif "request_id" in internal:
            args["request_id"] = str(uuid4())
        return await forward_raw(**args)

    return Tool.from_tool(
        tool,
        transform_args=transforms,
        transform_fn=call,
        annotations=ToolAnnotations(read_only_hint=True),
    )


async def create_server(http, universe):
    spec = read_contract(json.loads(CONTRACT.read_text()), universe)
    generated = FastMCP.from_openapi(
        openapi_spec=spec,
        client=http,
        forward_client_headers=False,
        validate_output=False,
    )
    server = FastMCP(
        "Orbit Imperium", instructions="Read the empire connected by this API key."
    )
    for tool in await generated.list_tools():
        server.add_tool(empire_tool(tool, http, universe))
    return server


async def main():
    key = os.environ.get("ORBIT_API_KEY", "")
    base, universe = connection(os.environ.get("ORBIT_UNIVERSE_API", ""), key)
    async with httpx2.AsyncClient(
        base_url=base,
        headers={"Authorization": f"Bearer {key}"},
        follow_redirects=False,
    ) as http:
        server = await create_server(http, universe)
        await server.run_async(transport="stdio", show_banner=False)


if __name__ == "__main__":
    asyncio.run(main())
