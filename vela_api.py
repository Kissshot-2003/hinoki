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
            "cull": kw.get("cull", False),
            "tooltip": kw.get("tooltip"),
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


def radio(key, label, selected=False, **kw):
    """Radio option. Exclusivity within a group is the caller's responsibility."""
    return El(key, "radio", label=label, value="1" if selected else "0", **kw)


def progress(key, value, **kw):
    """0-100 progress bar (AccessKit ProgressIndicator)."""
    return El(key, "progress", value=str(value), **kw)


def slider(key, value=50, **kw):
    return El(key, "slider", value=str(value), **kw)


def textarea(key, value="", **kw):
    kw.setdefault("multiline", True)
    kw.setdefault("height", 96)
    return El(key, "input", value=value, **kw)


def scroll(key="scroll", **kw):
    return El(key, "scroll", **kw)


def divider(key="divider", **kw):
    """1px horizontal rule (role 'divider' is skipped by the AX projection)."""
    kw.setdefault("height", 1)
    return El(key, "divider", **kw)


def spacer(height=8, key="spacer"):
    """Flexible vertical gap with an explicit height."""
    return El(key, "column", height=height)


def badge(key, label, bg="#E0ECFF", fg="#216EEA", **kw):
    """Pill-style small label built from a text node with a background."""
    kw.setdefault("font_size", 12)
    kw.setdefault("radius", 9)
    return El(key, "text", label=label, bg=hex_color(bg), fg=hex_color(fg), **kw)


class Theme:
    """Design tokens resolved into concrete node fields at build time.

    Styles stay data: every resolved value ends up on the Node tree, so the
    semantic tree / AX tree / AI inspect see exactly what was rendered.
    """

    def __init__(self, **tokens):
        self.tokens = dict(tokens)

    def _t(self, key, default=None, **over):
        return over.get(key, self.tokens.get(key, default))

    def text(self, key, label, variant="body", **kw):
        sizes = {"h1": self._t("font_h1", 22), "h2": self._t("font_h2", 18),
                 "body": self._t("font", 14), "small": self._t("font_small", 12)}
        colors = {"h1": self._t("fg"), "h2": self._t("fg"),
                  "body": self._t("muted"), "small": self._t("muted")}
        kw.setdefault("font_size", sizes.get(variant, self._t("font", 14)))
        if colors.get(variant):
            kw.setdefault("fg", hex_color(colors[variant]))
        return text(key, label, **kw)

    def button(self, key, label, variant="primary", **kw):
        if variant == "primary":
            kw.setdefault("bg", hex_color(self._t("primary", "#216EEA")))
            kw.setdefault("fg", hex_color(self._t("on_primary", "#FFFFFF")))
        else:
            kw.setdefault("bg", hex_color(self._t("card_alt", "#E5E9F2")))
            kw.setdefault("fg", hex_color(self._t("fg", "#33415C")))
        kw.setdefault("radius", self._t("radius_btn", 8))
        return button(key, label, **kw)

    def card(self, key="card", **kw):
        kw.setdefault("padding", self._t("padding", 16))
        kw.setdefault("gap", self._t("gap", 10))
        kw.setdefault("bg", hex_color(self._t("card", "#FFFFFF")))
        kw.setdefault("radius", self._t("radius", 10))
        return col(key, **kw)

    def input(self, key, value="", **kw):
        kw.setdefault("fg", hex_color(self._t("fg", "#141E33")))
        return El(key, "input", value=value, **kw)

    def root(self, key="root", **kw):
        kw.setdefault("padding", self._t("padding_root", 24))
        kw.setdefault("gap", self._t("gap_root", 12))
        kw.setdefault("bg", hex_color(self._t("bg", "#F4F6FA")))
        return col(key, **kw)


LIGHT_THEME = Theme(
    bg="#F4F6FA", fg="#141E33", muted="#4B5870", card="#FFFFFF", card_alt="#E5E9F2",
    primary="#216EEA", on_primary="#FFFFFF", radius=10, radius_btn=8,
    padding=16, gap=10, font=14, font_small=12, font_h1=22, font_h2=18,
)
DARK_THEME = Theme(
    bg="#0F1420", fg="#E6EAF2", muted="#9AA5B8", card="#1A2130", card_alt="#243044",
    primary="#4C8DFF", on_primary="#FFFFFF", radius=10, radius_btn=8,
    padding=16, gap=10, font=14, font_small=12, font_h1=22, font_h2=18,
)


def patch(tx, *ops):
    """Build an atomic patch payload from ops (dicts)."""
    import json
    return json.dumps({"tx": tx, "ops": list(ops)}, ensure_ascii=False)
