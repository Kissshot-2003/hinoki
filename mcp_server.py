"""Minimal MCP (Model Context Protocol) server exposing a Hinoki App over stdio.

An agent can build, inspect, patch and screenshot the UI through the same
semantic tree the window renders from. Transport: newline-delimited JSON-RPC 2.0
(the MCP stdio transport).

Usage:
  python mcp_server.py                # headless (patches + screenshots)
  python mcp_server.py --window       # also open the live wgpu window
  python mcp_server.py --tree ui.json # start from a saved UI tree
  python mcp_server.py --read-only    # inspection tools only (no set_tree/patch/...)
  python mcp_server.py --screenshot-dir out   # confine screenshot writes to a dir

Security model: this server is intended for a trusted local agent on the same
machine. Passwords are masked by the framework before any event / view / trace
is produced, so they cannot be read back through these tools. Use --read-only
and --screenshot-dir when exposing the server to less trusted automation.
"""
import argparse
import json
import os
import sys

import hinoki


TOOLS = [
    {
        "name": "set_tree",
        "description": "Replace the whole UI tree (atomic). Pass the Node tree as JSON.",
        "inputSchema": {
            "type": "object",
            "properties": {"tree": {"type": "string", "description": "JSON Node tree"}},
            "required": ["tree"],
        },
    },
    {
        "name": "patch",
        "description": "Apply an atomic PatchRequest ({\"tx\": ..., \"ops\": [...]}). All ops succeed or the tree is rolled back.",
        "inputSchema": {
            "type": "object",
            "properties": {"patch": {"type": "string", "description": "JSON PatchRequest"}},
            "required": ["patch"],
        },
    },
    {
        "name": "inspect",
        "description": "Token-budgeted semantic view of the UI, interactive nodes first.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "max_tokens": {"type": "integer", "default": 600},
                "max_depth": {"type": "integer", "default": 6},
            },
        },
    },
    {
        "name": "dump_tree",
        "description": "Full semantic tree with layout bounds and control values.",
        "inputSchema": {
            "type": "object",
            "properties": {"compact": {"type": "boolean", "default": True}},
        },
    },
    {
        "name": "events",
        "description": "Drain queued UI events (click / change / select / scroll / focus / ime).",
        "inputSchema": {"type": "object", "properties": {}},
    },
    {
        "name": "ax_tree",
        "description": "AccessKit (UIA) projection of the same tree: roles, actions, focus.",
        "inputSchema": {"type": "object", "properties": {}},
    },
    {
        "name": "screenshot",
        "description": "Render the current UI to a PNG (same frame source as the GPU window).",
        "inputSchema": {
            "type": "object",
            "properties": {
                "path": {"type": "string", "default": "screenshot.png"},
                "width": {"type": "integer", "default": 960},
                "height": {"type": "integer", "default": 640},
            },
        },
    },
    {
        "name": "focus",
        "description": "Set keyboard focus by node id (null clears it).",
        "inputSchema": {
            "type": "object",
            "properties": {"id": {"type": ["string", "null"]}},
            "required": ["id"],
        },
    },
    {
        "name": "edit_key",
        "description": "Drive the keyboard editing path: key = insert/backspace/delete/left/right/up/down/home/end/enter/escape or a ctrl chord (a/c/x/v).",
        "inputSchema": {
            "type": "object",
            "properties": {
                "key": {"type": "string"},
                "text": {"type": "string"},
                "shift": {"type": "boolean", "default": False},
                "ctrl": {"type": "boolean", "default": False},
            },
            "required": ["key"],
        },
    },
    {
        "name": "scroll",
        "description": "Set the scroll offset of a scroll container.",
        "inputSchema": {
            "type": "object",
            "properties": {"id": {"type": "string"}, "offset": {"type": "number"}},
            "required": ["id", "offset"],
        },
    },
    {
        "name": "animate",
        "description": "Spring-animate a node property (width/height/padding/gap/radius/font_size/scroll_y) to a target.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "id": {"type": "string"},
                "prop": {"type": "string"},
                "to": {"type": "number"},
                "stiffness": {"type": "number", "default": 170.0},
                "damping": {"type": "number", "default": 26.0},
            },
            "required": ["id", "prop", "to"],
        },
    },
]


MUTATING_TOOLS = {"set_tree", "patch", "focus", "edit_key", "scroll", "animate"}


def confined_screenshot_path(raw_path: str, out_dir: str) -> str:
    """Resolve a screenshot path inside `out_dir` (only the file name is honoured)."""
    root = os.path.realpath(out_dir)
    os.makedirs(root, exist_ok=True)
    name = os.path.basename(str(raw_path).replace("\\", "/").rstrip("/")) or "screenshot.png"
    if not name.lower().endswith(".png"):
        name += ".png"
    return os.path.join(root, name)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--window", action="store_true", help="open the live wgpu window")
    ap.add_argument("--tree", help="initial UI tree JSON file")
    ap.add_argument("--read-only", action="store_true",
                    help="disable mutating tools (set_tree/patch/focus/edit_key/scroll/animate)")
    ap.add_argument("--screenshot-dir", metavar="DIR",
                    help="write screenshots into DIR only (paths from the agent are reduced to a file name)")
    args = ap.parse_args()

    app = hinoki.App()
    if args.tree:
        with open(args.tree, encoding="utf-8") as f:
            app.set_tree(f.read())

    def call(name, a):
        if args.read_only and name in MUTATING_TOOLS:
            raise PermissionError(f"tool '{name}' is disabled in --read-only mode")
        if name == "set_tree":
            app.set_tree(a["tree"]); return "ok"
        if name == "patch":
            return app.apply_patch(a["patch"])
        if name == "inspect":
            return app.inspect(int(a.get("max_tokens", 600)), int(a.get("max_depth", 6)))
        if name == "dump_tree":
            return app.dump_tree(bool(a.get("compact", True)))
        if name == "events":
            return app.events()
        if name == "ax_tree":
            return app.ax_tree()
        if name == "screenshot":
            path = a.get("path", "screenshot.png")
            if args.screenshot_dir:
                path = confined_screenshot_path(path, args.screenshot_dir)
            app.render_png(path, int(a.get("width", 960)), int(a.get("height", 640)))
            return json.dumps({"saved": path})
        if name == "focus":
            app.set_focus(a.get("id")); return "ok"
        if name == "edit_key":
            handled = app.edit_key(a["key"], a.get("text"),
                                   bool(a.get("shift", False)), bool(a.get("ctrl", False)))
            return json.dumps({"handled": handled})
        if name == "scroll":
            app.scroll_to(a["id"], float(a["offset"])); return "ok"
        if name == "animate":
            app.animate(a["id"], a["prop"], float(a["to"]),
                        float(a.get("stiffness", 170.0)), float(a.get("damping", 26.0)))
            return "ok"
        raise ValueError(f"unknown tool: {name}")

    if args.window:
        app.start()

    def send(obj):
        sys.stdout.write(json.dumps(obj, ensure_ascii=False) + "\n")
        sys.stdout.flush()

    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            msg = json.loads(line)
        except json.JSONDecodeError:
            continue
        method = msg.get("method")
        mid = msg.get("id")
        if method is None or mid is None:
            continue  # responses / notifications need no reply
        if method == "initialize":
            params = msg.get("params") or {}
            result = {
                "protocolVersion": params.get("protocolVersion", "2024-11-05"),
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "hinoki", "version": "0.2.0"},
            }
        elif method == "ping":
            result = {}
        elif method == "tools/list":
            result = {"tools": TOOLS}
        elif method == "resources/list":
            result = {"resources": []}
        elif method == "prompts/list":
            result = {"prompts": []}
        elif method == "tools/call":
            params = msg.get("params") or {}
            name = params.get("name")
            try:
                text = call(name, params.get("arguments") or {})
                result = {"content": [{"type": "text", "text": text}], "isError": False}
            except Exception as e:  # tool errors are reported in-band per MCP
                result = {"content": [{"type": "text", "text": f"{type(e).__name__}: {e}"}], "isError": True}
        else:
            send({"jsonrpc": "2.0", "id": mid,
                  "error": {"code": -32601, "message": f"method not found: {method}"}})
            continue
        send({"jsonrpc": "2.0", "id": mid, "result": result})

    if args.window:
        app.stop()
    return 0


if __name__ == "__main__":
    sys.exit(main())
