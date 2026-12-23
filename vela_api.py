"""Rune-style declarative element builder for Vela (Python side)."""
import json


def rgba(r, g, b, a=1.0):
    return [r / 255.0, g / 255.0, b / 255.0, a]


def hex_color(s, a=1.0):
    s = s.lstrip("#")
    return rgba(int(s[0:2], 16), int(s[2:4], 16), int(s[4:6], 16), a)


class El:
    def __init__(self, key, role="column", **kw):
        self.data = {
            "id": key,
            "role": role,
            "label": kw.get("label", ""),
            "value": kw.get("value", ""),
            "width": kw.get("width"),
            "height": kw.get("height"),
            "padding": kw.get("padding", 0.0),
            "gap": kw.get("gap", 0.0),
            "bg": kw.get("bg"),
            "fg": kw.get("fg"),
            "font_size": kw.get("font_size", 14.0),
            "radius": kw.get("radius", 0.0),
            "enabled": kw.get("enabled", True),
            "multiline": kw.get("multiline", False),
            "scroll_y": kw.get("scroll_y", 0.0),
            "children": [],
        }

    def child(self, *children):
        for c in children:
            self.data["children"].append(c.data if isinstance(c, El) else c)
        return self

    def to_json(self):
        return json.dumps(self.data, ensure_ascii=False)


def el(key, role="column", **kw):
    return El(key, role, **kw)


def col(key="col", **kw):
    return El(key, "column", **kw)


def row(key="row", **kw):
    return El(key, "row", **kw)


def text(key, label, **kw):
    return El(key, "text", label=label, **kw)


def button(key, label, **kw):
    return El(key, "button", label=label, **kw)


def input(key, value="", **kw):
    return El(key, "input", value=value, **kw)


def checkbox(key, label, checked=False, **kw):
    return El(key, "checkbox", label=label, value="1" if checked else "0", **kw)


def slider(key, value=50, **kw):
    return El(key, "slider", value=str(value), **kw)


def textarea(key, value="", **kw):
    kw.setdefault("multiline", True)
    kw.setdefault("height", 96)
    return El(key, "input", value=value, **kw)


def scroll(key="scroll", **kw):
    return El(key, "scroll", **kw)


def patch(tx, *ops):
    """Build an atomic patch payload from ops (dicts)."""
    import json
    return json.dumps({"tx": tx, "ops": list(ops)}, ensure_ascii=False)
