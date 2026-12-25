"""Declarative element builder for Hinoki (Python side)."""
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
            "padding_x": kw.get("padding_x"),
            "padding_y": kw.get("padding_y"),
            "gap": kw.get("gap", 0.0),
            "bg": kw.get("bg"),
            "fg": kw.get("fg"),
            "font_size": kw.get("font_size", 14.0),
            "radius": kw.get("radius", 0.0),
            "enabled": kw.get("enabled", True),
            "multiline": kw.get("multiline", False),
            "password": kw.get("password", False),
            "scroll_y": kw.get("scroll_y", 0.0),
            "cull": kw.get("cull", False),
            "tooltip": kw.get("tooltip"),
            "image": kw.get("image"),
            "icon": kw.get("icon"),
            "hover_bg": kw.get("hover_bg"),
            "hover_fg": kw.get("hover_fg"),
            "spans": list(kw.get("spans", [])),
            "wrap": kw.get("wrap", False),
            "overlay": kw.get("overlay", False),
            "anchor": kw.get("anchor"),
            "min_width": kw.get("min_width"),
            "max_width": kw.get("max_width"),
            "columns": kw.get("columns"),
            "children": [],
        }
        if kw.get("drag"):
            self.data["drag"] = kw["drag"]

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


def link(key, label, **kw):
    """Hyperlink-styled text (AccessKit Link, click emits a click event)."""
    return El(key, "link", label=label, **kw)


def img(key, path, width=None, height=80, **kw):
    """PNG image stretched into the node bounds (decoded once per process)."""
    return El(key, "image", image=path, width=width, height=height, **kw)


def sparkline(key, values, **kw):
    """Polyline chart from a sequence of numbers (normalized to the node height)."""
    kw.setdefault("height", 40)
    return El(key, "spark", value=",".join(str(v) for v in values), **kw)


def switch(key, label, checked=False, **kw):
    """Toggle switch (AccessKit Switch with toggled state)."""
    return El(key, "switch", label=label, value="1" if checked else "0", **kw)


def grid(key="grid", columns=2, **kw):
    """Column laid out as a grid of `columns` equal-width cells per row."""
    return El(key, "column", columns=columns, **kw)


def span(start, end, fg=None, bold=False):
    """Styled char range for rich text: text('t', 'Hello', spans=[span(0, 2, '#F00')])."""
    return {"start": start, "end": end, "fg": hex_color(fg) if fg else None, "bold": bold}


def table(key, headers, rows, widths=None, header_bg="#E5E9F2", row_bg=None, fg="#141E33"):
    """Simple table: header row + divider + data rows (each row is a flex row)."""
    widths = widths or [None] * len(headers)
    box = col(key, gap=0)
    hdr = row(f"{key}_head", gap=8, padding=6, bg=hex_color(header_bg))
    for i, h in enumerate(headers):
        hdr.child(text(f"{key}_h{i}", str(h), font_size=13, fg=hex_color(fg), width=widths[i]))
    box.child(hdr).child(divider(f"{key}_sep"))
    for r, cells in enumerate(rows):
        rr = row(f"{key}_r{r}", gap=8, padding=4)
        if row_bg:
            rr.data["bg"] = hex_color(row_bg)
        for i, cell in enumerate(cells):
            rr.child(text(f"{key}_c{r}_{i}", str(cell), font_size=13, fg=hex_color(fg),
                          width=widths[i]))
        box.child(rr)
    return box


def modal(key, *content, width=460, height=None, bg="#FFFFFF", backdrop=True, dim=0.55):
    """Overlay modal: dimmed backdrop + centered dialog card. Returns a list of Els."""
    out = []
    if backdrop:
        out.append(El(f"{key}_backdrop", "column", bg=[0.0, 0.0, 0.0, dim], overlay=True))
    dlg = col(key, gap=12, padding=18, bg=hex_color(bg), radius=12,
              width=width, height=height, overlay=True)
    dlg.child(*content)
    out.append(dlg)
    return out


def menu(key, *items, x=0, y=0, width=180, item_height=36, bg="#1A2130"):
    """Anchored overlay menu (a popup list of buttons under a point)."""
    box = col(key, gap=2, padding=4, bg=hex_color(bg), radius=8, overlay=True,
              anchor=[x, y, width, item_height * len(items) + 8])
    box.child(*items)
    return box


def slider(key, value=50, **kw):
    return El(key, "slider", value=str(value), **kw)


def textarea(key, value="", **kw):
    kw.setdefault("multiline", True)
    kw.setdefault("height", 96)
    return El(key, "input", value=value, **kw)


def password(key, value="", **kw):
    """Masked single-line input (AccessKit PasswordInput; AI tree sees bullets)."""
    kw.setdefault("password", True)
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


ALERT_TONES = {
    "info": ("#E8F1FF", "#1D4ED8"),
    "success": ("#EAF9F0", "#15803D"),
    "warning": ("#FFF7E6", "#B45309"),
    "error": ("#FDECEC", "#B91C1C"),
}


def alert(key, message, kind="info", **kw):
    """Inline alert banner (AccessKit Alert). kind: info / success / warning / error."""
    bg, fg = ALERT_TONES.get(kind, ALERT_TONES["info"])
    kw.setdefault("bg", hex_color(bg))
    kw.setdefault("fg", hex_color(fg))
    kw.setdefault("padding", 10)
    kw.setdefault("radius", 8)
    box = El(key, "alert", label=message, **kw)
    box.child(text(f"{key}_text", message, font_size=kw.get("font_size", 13), fg=kw["fg"]))
    return box


def tag(key, label, tone="neutral", **kw):
    """Compact status tag pill (AccessKit Label; row-like centering inside the box).

    Give an explicit width when used inside a row; tone: neutral/primary/success/warning/error.
    """
    tones = {
        "neutral": ("#E5E9F2", "#33415C"), "primary": ("#E0ECFF", "#216EEA"),
        "success": ("#DCFCE7", "#15803D"), "warning": ("#FEF3C7", "#B45309"),
        "error": ("#FEE2E2", "#B91C1C"),
    }
    bg, fg = tones.get(tone, tones["neutral"])
    kw.setdefault("font_size", 12)
    kw.setdefault("radius", 9)
    kw.setdefault("bg", hex_color(bg))
    kw.setdefault("fg", hex_color(fg))
    return El(key, "tag", label=label, **kw)


def avatar(key, initials, size=36, bg="#216EEA", fg="#FFFFFF", **kw):
    """Circular initials avatar (AccessKit Image) with centered text."""
    kw.setdefault("width", size)
    kw.setdefault("height", size)
    kw.setdefault("bg", hex_color(bg))
    kw.setdefault("fg", hex_color(fg))
    kw.setdefault("radius", size / 2.0)
    return El(key, "avatar", label=initials, **kw)


def toolbar(key, *children, **kw):
    """Horizontal toolbar row (AccessKit Toolbar)."""
    kw.setdefault("gap", 6)
    kw.setdefault("padding", 6)
    kw.setdefault("radius", 8)
    kw.setdefault("bg", hex_color("#E5E9F2"))
    box = El(key, "toolbar", **kw)
    box.child(*children)
    return box


def breadcrumb(key, items, **kw):
    """Breadcrumb trail (AccessKit Navigation): links for ancestors, text for the current page."""
    kw.setdefault("gap", 6)
    box = El(key, "breadcrumb", **kw)
    for i, item in enumerate(items):
        if i > 0:
            box.child(text(f"{key}_sep{i}", "›", font_size=13, fg=hex_color("#8794AB"), height=20))
        if i == len(items) - 1:
            box.child(text(f"{key}_i{i}", str(item), font_size=13, fg=hex_color("#141E33"), height=20))
        else:
            box.child(link(f"{key}_i{i}", str(item), font_size=13, height=20))
    return box


class TabList:
    """ARIA tablist: role 'tablist' row + 'tab' children with selected value ('1'/'0').

    The app drives it from click events: `if tabs.handle(app, ev): ...` syncs the
    tab children atomically through one patch.
    """

    def __init__(self, key, labels, active=0, width=110):
        self.key = key
        self.labels = list(labels)
        self.active = active
        self.width = width

    def _tabs(self):
        out = []
        for i, lab in enumerate(self.labels):
            on = i == self.active
            out.append(El(f"{self.key}_tab{i}", "tab", label=lab,
                          value="1" if on else "0", width=self.width, height=32, radius=8,
                          bg=hex_color("#216EEA") if on else hex_color("#E5E9F2"),
                          fg=hex_color("#FFFFFF") if on else hex_color("#33415C")))
        return out

    def el(self):
        r = El(self.key, "tablist", height=32, gap=4)
        r.child(*self._tabs())
        return r

    def handle(self, app, ev):
        """Apply a click event; returns True when the active tab changed."""
        eid = ev.get("id", "")
        if ev.get("type") != "click" or not eid.startswith(f"{self.key}_tab"):
            return False
        try:
            i = int(eid[len(self.key) + 4:])
        except ValueError:
            return False
        if i == self.active or not (0 <= i < len(self.labels)):
            return False
        self.active = i
        sync_children(app, self.key, self._tabs())
        return True


class Stepper:
    """Numeric stepper: dec / value / inc buttons, clamped to [lo, hi]."""

    def __init__(self, key, value=0, lo=0, hi=10, step=1, button_width=34, fmt=None):
        self.key = key
        self.lo = lo
        self.hi = hi
        self.step = step
        self.value = max(lo, min(hi, value))
        self.button_width = button_width
        self.fmt = fmt or (lambda v: str(v))

    def _kids(self):
        return [
            button(f"{self.key}_dec", "−", width=self.button_width, height=30),
            text(f"{self.key}_val", self.fmt(self.value), width=52, height=30, font_size=14),
            button(f"{self.key}_inc", "+", width=self.button_width, height=30),
        ]

    def el(self):
        r = row(f"{self.key}_box", gap=4, height=30)
        r.child(*self._kids())
        return r

    def handle(self, app, ev):
        """Apply a click event; returns True when the value changed and was patched."""
        if ev.get("type") != "click":
            return False
        eid = ev.get("id", "")
        if eid == f"{self.key}_dec":
            self.value = max(self.lo, self.value - self.step)
        elif eid == f"{self.key}_inc":
            self.value = min(self.hi, self.value + self.step)
        else:
            return False
        sync_children(app, f"{self.key}_box", self._kids())
        return True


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


def find_node(app, node_id):
    """Depth-first search of the semantic tree; returns the node dict or None."""
    stack = [json.loads(app.dump_tree(False))]
    while stack:
        n = stack.pop()
        if n["id"] == node_id:
            return n
        stack.extend(n.get("children", []))
    return None


def sync_children(app, parent_id, children):
    """Atomically replace all children of parent_id with the given El nodes."""
    parent = find_node(app, parent_id)
    ops = [{"op": "remove", "id": c["id"]} for c in (parent or {}).get("children", [])]
    ops += [{"op": "insert", "parent": parent_id, "index": i, "node": c.data}
            for i, c in enumerate(children)]
    if ops:
        return app.apply_patch(patch("sync-children", *ops))
    return True


class Dropdown:
    """In-flow dropdown: owns open/selected state and patches only its own subtree."""

    def __init__(self, key, options, width=180, placeholder="请选择", button_kw=None):
        self.key = key
        self.options = list(options)
        self.width = width
        self.placeholder = placeholder
        self.button_kw = dict(button_kw or {})
        self.open = False
        self.selected = None

    def el(self):
        box = col(f"{self.key}_box", gap=4)
        box.child(self._toggle())
        if self.open:
            box.child(*self._options())
        return box

    def _toggle(self):
        label = str(self.selected) if self.selected is not None else self.placeholder
        return button(f"{self.key}_toggle", label + (" ▲" if self.open else " ▼"),
                      width=self.width, **self.button_kw)

    def _options(self):
        return [button(f"{self.key}_opt{i}", str(o), width=self.width, **self.button_kw)
                for i, o in enumerate(self.options)]

    def handle(self, app, ev):
        """Apply a click event; returns True when the dropdown subtree was patched."""
        if ev.get("type") != "click":
            return False
        eid = ev.get("id", "")
        if eid == f"{self.key}_toggle":
            self.open = not self.open
        elif self.open and eid.startswith(f"{self.key}_opt"):
            self.selected = self.options[int(eid[len(self.key) + 4:])]
            self.open = False
        else:
            return False
        kids = [self._toggle()] + (self._options() if self.open else [])
        sync_children(app, f"{self.key}_box", kids)
        return True


class Collapsing:
    """Collapsible section: the header button toggles a child column in place."""

    def __init__(self, key, title, *children, open=False, width=None):
        self.key = key
        self.title = title
        self.children = list(children)
        self.open = open
        self.width = width

    def _head(self):
        return button(f"{self.key}_head",
                      ("▾ " if self.open else "▸ ") + self.title, width=self.width)

    def _body(self):
        return col(f"{self.key}_body", gap=6).child(*self.children)

    def el(self):
        box = col(f"{self.key}_box", gap=4)
        box.child(self._head())
        if self.open:
            box.child(self._body())
        return box

    def handle(self, app, ev):
        """Returns True when the section was toggled and patched."""
        if ev.get("type") != "click" or ev.get("id") != f"{self.key}_head":
            return False
        self.open = not self.open
        kids = [self._head()] + ([self._body()] if self.open else [])
        sync_children(app, f"{self.key}_box", kids)
        return True


class Toast:
    """Transient overlay notification (bottom-right); the app loop ticks it."""

    def __init__(self, key="toast", width=320, ttl=3.0):
        self.key = key
        self.width = width
        self.ttl = ttl
        self.remaining = 0.0

    def show(self, app, message, ttl=None):
        self.close(app)
        self.remaining = self.ttl if ttl is None else ttl
        vw, vh = app.viewport()
        box = col(self.key, gap=4, padding=10, bg=hex_color("#1F2937"), radius=8,
                  overlay=True, anchor=[vw - self.width - 20, vh - 64, self.width, 44])
        box.child(text(f"{self.key}_text", message, font_size=13, fg=hex_color("#FFFFFF")))
        n = len((find_node(app, "root") or {}).get("children", []))
        app.apply_patch(patch("toast", {"op": "insert", "parent": "root", "index": n, "node": box.data}))

    def tick(self, app, dt):
        if self.remaining <= 0:
            return False
        self.remaining -= dt
        if self.remaining <= 0:
            self.close(app)
            return True
        return False

    def close(self, app):
        if find_node(app, self.key) is not None:
            app.apply_patch(patch("toast-close", {"op": "remove", "id": self.key}))
        self.remaining = 0.0


class Tabs:
    """Tab bar state; the app renders the content for `active`."""

    def __init__(self, key, labels, width=110):
        self.key = key
        self.labels = list(labels)
        self.width = width
        self.active = 0

    def _tabs(self):
        out = []
        for i, lab in enumerate(self.labels):
            on = i == self.active
            out.append(button(f"{self.key}_tab{i}", lab, width=self.width,
                              bg=hex_color("#216EEA") if on else hex_color("#E5E9F2"),
                              fg=hex_color("#FFFFFF") if on else hex_color("#33415C")))
        return out

    def el(self):
        r = row(f"{self.key}_bar", gap=6)
        r.child(*self._tabs())
        return r

    def handle(self, app, ev):
        """Apply a click event; returns True when the active tab changed."""
        eid = ev.get("id", "")
        if ev.get("type") != "click" or not eid.startswith(f"{self.key}_tab"):
            return False
        i = int(eid[len(f"{self.key}_tab"):])
        if i == self.active:
            return False
        self.active = i
        sync_children(app, f"{self.key}_bar", self._tabs())
        return True


# ---------------------------------------------------------------------------
# Frameless window chrome + in-canvas dialogs (replace OS-drawn frames and
# native message boxes / file pickers with nodes from the same semantic tree)
# ---------------------------------------------------------------------------
import fnmatch
import os


def _overlay_ids_present(app, ids):
    return [i for i in ids if find_node(app, i) is not None]


def _insert_overlays(app, parent_id, ids, els, tx):
    """Atomically (re)place overlay nodes at the end of `parent_id`'s children."""
    ops = [{"op": "remove", "id": nid} for nid in _overlay_ids_present(app, ids)]
    root = find_node(app, parent_id) or {}
    n = len([c for c in root.get("children", []) if c.get("id") not in ids])
    for e in els:
        ops.append({"op": "insert", "parent": parent_id, "index": n, "node": e.data})
        n += 1
    if ops:
        app.apply_patch(patch(tx, *ops))


def _remove_overlays(app, ids, tx):
    ops = [{"op": "remove", "id": nid} for nid in _overlay_ids_present(app, ids)]
    if ops:
        app.apply_patch(patch(tx, *ops))


def _rgba_opt(v):
    """Accept a hex string or an [r, g, b, a] list; None stays None."""
    if v is None:
        return None
    return hex_color(v) if isinstance(v, str) else list(v)


class WindowControls:
    """Minimize / maximize-restore / close buttons for a frameless window.

    Put `drag="window"` on the title-bar row: the framework drags the window
    from there and double-click toggles maximize. Interactive roles stop the
    drag inheritance, so these buttons stay clickable. Forward interaction
    events to `handle(app, ev)`.

    Buttons draw built-in vector icons (`icon="min" | "max" | "restore" |
    "close"`) instead of Unicode glyphs, so the strokes look identical no
    matter which fallback font is active and sit centred in the button.
    `gap` separates the buttons into distinct hit targets; hover uses a
    rounded block (the close button turns red) and `inset` leaves breathing
    room between the button blocks and the title bar edges.
    """
    def __init__(self, key="win", width=42, height=30, font_size=13, bg=None, fg=None,
                 close_fg=None, radius=6.0, restore_glyph="□",
                 buttons=("min", "max", "close"), gap=2,
                 hover_bg=None, close_hover_bg="#E81123", close_hover_fg="#FFFFFF",
                 inset=None):
        self.key = key
        self.width = width
        self.height = height
        # Kept for backwards compatibility: icons are vector strokes now.
        self.font_size = font_size
        self.bg = _rgba_opt(bg)
        self.fg = _rgba_opt(fg)
        _close = _rgba_opt(close_fg)
        self.close_fg = _close if _close is not None else self.fg
        self.radius = radius
        self.restore_glyph = restore_glyph
        self.gap = gap
        self.hover_bg = _rgba_opt(hover_bg)
        self.close_hover_bg = _rgba_opt(close_hover_bg)
        self.close_hover_fg = _rgba_opt(close_hover_fg)
        self.inset = (4 if height >= 36 else 2) if inset is None else inset
        # Subset/order of ("min", "max", "close"): compact dialogs often want
        # only a close button while the main window keeps all three.
        self.buttons = tuple(b for b in ("min", "max", "close") if b in tuple(buttons))

    def labels(self, maximized=False):
        """Accessible names (also shown to AI / tooltips); not drawn as text."""
        return {"min": "最小化", "max": "还原" if maximized else "最大化", "close": "关闭"}

    def el(self, maximized=False):
        labels = self.labels(maximized)
        icons = {"min": "min", "max": "restore" if maximized else "max", "close": "close"}
        n = max(1, len(self.buttons))
        # Fixed width: as a flex row child an explicit width keeps the buttons
        # flush right instead of stretching the bar across the leftover space.
        bar = row(f"{self.key}_bar",
                  width=self.width * n + self.gap * max(0, n - 1),
                  height=self.height, padding_y=self.inset, gap=self.gap)
        for name, tip in (("min", "最小化"),
                          ("max", "还原" if maximized else "最大化"),
                          ("close", "关闭")):
            if name not in self.buttons:
                continue
            is_close = name == "close"
            kw = dict(width=self.width, height=self.height - 2 * self.inset,
                      radius=self.radius, tooltip=tip, icon=icons[name])
            if self.bg is not None:
                kw["bg"] = self.bg
            kw["fg"] = self.close_fg if is_close else self.fg
            if is_close:
                if self.close_hover_bg is not None:
                    kw["hover_bg"] = self.close_hover_bg
                if self.close_hover_fg is not None:
                    kw["hover_fg"] = self.close_hover_fg
            elif self.hover_bg is not None:
                kw["hover_bg"] = self.hover_bg
            bar.child(button(f"{self.key}_{name}", labels[name], **kw))
        return bar

    def handle(self, app, ev):
        if ev.get("type") != "click":
            return False
        action = {
            f"{self.key}_min": "minimize",
            f"{self.key}_max": "toggle_maximize",
            f"{self.key}_close": "close",
        }.get(ev.get("id", ""))
        if action is None:
            return False
        app.window_action(action)
        return True


class FileDialog:
    """In-canvas file / folder picker that replaces the OS file dialog window.

    Rendered as overlay nodes inside the app's own window, so the picker is
    drawn, accessibility-exposed and headless-testable from the same tree.
    Usage: `dlg = FileDialog(mode="files", patterns=["*.zf"]); dlg.show(app)`;
    feed every interaction event to `dlg.handle(app, ev)` while `dlg.open`;
    once `open` turns False, `dlg.result` is the chosen path list ([] = cancel).

    Theme keys (hex): bg, fg, muted, card, border, accent, accent_fg, danger,
    selected, title_bg.
    """
    DEFAULT_THEME = dict(bg="#FFFFFF", fg="#141E33", muted="#5B6678", card="#F4F6FA",
                         border="#D5DCE8", accent="#216EEA", accent_fg="#FFFFFF",
                         danger="#C0392B", selected="#E3EEFF", title_bg="#F4F6FA")
    # Rendering cap: huge directories (WinSxS has 16k+ entries) would create
    # tens of thousands of nodes and freeze the UI on every navigate. Show the
    # first MAX_ROWS (dirs first) and let the user type a path to jump.
    MAX_ROWS = 300

    def __init__(self, key="filedlg", mode="files", title=None, start_dir=None,
                 patterns=None, width=760, height=480, theme=None, parent="root"):
        self.key = key
        self.mode = mode if mode in ("files", "folders") else "files"
        self.title = title or ("选择文件" if self.mode == "files" else "选择文件夹")
        self.patterns = [p.lower() for p in (patterns or ["*.*"])]
        self.width = width
        self.height = height
        self.t = dict(self.DEFAULT_THEME, **(theme or {}))
        self.parent = parent
        self.open = False
        self.result = None
        self.selected = set()
        self.view = []          # [(name, path, is_dir, size)] as shown
        self.error = ""
        cwd = start_dir or os.getcwd()
        if os.path.isfile(cwd):
            cwd = os.path.dirname(cwd)
        self.cwd = os.path.abspath(cwd if os.path.isdir(cwd) else os.getcwd())
        self.path_text = self.cwd
        self.places = self._places()
        self._scan()

    # ---- filesystem ----
    def _places(self):
        out = []

        def add(label, path):
            if path and os.path.isdir(path):
                ap = os.path.abspath(path)
                if all(ap.lower() != q.lower() for _, q in out):
                    out.append((label, ap))

        home = os.path.expanduser("~")
        add("主目录", home)
        add("桌面", os.path.join(home, "Desktop"))
        add("当前目录", os.getcwd())
        if os.name == "nt":
            try:
                import ctypes
                mask = ctypes.windll.kernel32.GetLogicalDrives()
                for i, ch in enumerate("ABCDEFGHIJKLMNOPQRSTUVWXYZ"):
                    if mask & (1 << i):
                        add(f"{ch}: 盘", f"{ch}:\\")
            except Exception:
                for ch in "CDEFGHIJKLMNOPQRSTUVWXYZ":
                    add(f"{ch}: 盘", f"{ch}:\\")
        elif os.path.isdir("/"):
            add("根目录 /", "/")
        return out

    def _scan(self):
        dirs, files, err = [], [], ""
        try:
            with os.scandir(self.cwd) as it:
                for e in it:
                    name = e.name
                    if name.startswith("."):
                        continue
                    try:
                        is_dir = e.is_dir()
                    except OSError:
                        continue
                    if is_dir:
                        dirs.append((name, e.path, True, 0))
                    elif self.mode == "files":
                        low = name.lower()
                        if any(fnmatch.fnmatch(low, pat) for pat in self.patterns):
                            try:
                                size = e.stat().st_size
                            except OSError:
                                size = 0
                            files.append((name, e.path, False, size))
        except OSError as ex:
            err = f"无法读取目录: {ex}"
        dirs.sort(key=lambda x: x[0].lower())
        files.sort(key=lambda x: x[0].lower())
        self.view = dirs + files
        self.error = err

    def _navigate(self, path):
        path = os.path.abspath(path)
        if not os.path.isdir(path):
            self.error = f"目录不存在: {path}"
            return False
        old = (self.cwd, self.path_text, self.view, self.error)
        self.cwd = path
        self.path_text = path
        self.selected.clear()
        self._scan()
        if self.error:
            self.cwd, self.path_text, self.view, self.error = old
            return False
        return True

    # ---- rendering ----
    def _els(self):
        t, k = self.t, self.key
        hx = hex_color
        body_h = self.height - 38 - 1 - 1 - 48
        list_h = max(60, body_h - 80)
        card = col(k, gap=0, padding=0, bg=hx(t["bg"]), radius=10,
                   width=self.width, height=self.height, overlay=True)
        head = row(f"{k}_head", height=38, gap=8, padding=8, bg=hx(t["title_bg"]))
        head.child(text(f"{k}_title", self.title, height=22, font_size=14, fg=hx(t["fg"]),
                        spans=[span(0, 9999, bold=True)]))
        head.child(button(f"{k}_close", "×", width=30, height=22, font_size=13,
                          bg=hx(t["title_bg"]), fg=hx(t["muted"]), radius=6, tooltip="取消"))
        card.child(head)
        card.child(col(f"{k}_sep1", height=1, bg=hx(t["border"])))

        body = row(f"{k}_body_row", height=body_h, gap=0)
        places = col(f"{k}_places", width=142, height=body_h, gap=2, padding=8, bg=hx(t["card"]))
        places.child(text(f"{k}_places_title", "位置", height=20, font_size=11, fg=hx(t["muted"])))
        for i, (label, path) in enumerate(self.places):
            short = label if len(label) <= 10 else label[:9] + "…"
            places.child(button(f"{k}_place_{i}", short, width=126, height=24, font_size=12,
                                bg=hx(t["card"]), fg=hx(t["fg"]), radius=5, tooltip=path))
        body.child(places)
        body.child(col(f"{k}_vsep", width=1, height=body_h, bg=hx(t["border"])))

        main = col(f"{k}_main", gap=6, padding=10)
        tb = row(f"{k}_toolbar", height=30, gap=6)
        tb.child(button(f"{k}_up", "↑ 上级", width=76, height=30, font_size=12,
                        bg=hx(t["card"]), fg=hx(t["fg"]), radius=6, tooltip="上一级目录"))
        tb.child(input(f"{k}_path", self.path_text, height=30, font_size=12, fg=hx(t["fg"]),
                       radius=6))
        main.child(tb)

        lst = scroll(f"{k}_list", height=list_h, bg=hx(t["card"]), radius=6,
                     padding=4, gap=1, cull=True)
        if not self.view:
            lst.child(text(f"{k}_empty", "（此目录没有可选项）", font_size=12,
                           fg=hx(t["muted"]), padding=6))
        shown = self.view[:self.MAX_ROWS]
        for i, (name, path, is_dir, size) in enumerate(shown):
            sel = path in self.selected
            r = row(f"{k}_row_{i}", height=26, gap=6,
                    bg=hx(t["selected"]) if sel else None)
            if is_dir and self.mode == "folders":
                r.child(button(f"{k}_open_{i}", "›", width=22, height=24, font_size=14,
                               bg=hx(t["card"]), fg=hx(t["muted"]), radius=4, tooltip="打开此文件夹"))
            label = ("› " + name) if is_dir else name
            r.child(text(f"{k}_item_{i}", label, height=24, font_size=12,
                         fg=hx(t["accent"]) if sel else hx(t["fg"]), tooltip=path))
            if not is_dir:
                r.child(text(f"{k}_size_{i}", _fmt_size(size), width=72, height=24,
                             font_size=11, fg=hx(t["muted"])))
            lst.child(r)
        if len(self.view) > len(shown):
            lst.child(text(f"{k}_more",
                           f"… 仅显示前 {len(shown)} 项，共 {len(self.view)} 项（可直接输入路径跳转）",
                           height=26, font_size=11, fg=hx(t["muted"])))
        main.child(lst)

        if self.error:
            status, scolor = self.error, t["danger"]
        else:
            status = f"已选 {len(self.selected)} 项 · 共 {len(self.view)} 项"
            scolor = t["muted"]
        main.child(text(f"{k}_status", status, height=18, font_size=11, fg=hx(scolor)))
        body.child(main)
        card.child(body)

        card.child(col(f"{k}_sep2", height=1, bg=hx(t["border"])))
        foot = row(f"{k}_foot", height=48, gap=8, padding=9)
        hint = ("单击选择文件（可多选）· Enter 确认 · Esc 取消" if self.mode == "files"
                else "单击选择文件夹（可多选），› 进入 · Enter 确认 · Esc 取消")
        foot.child(text(f"{k}_hint", hint, height=30, font_size=11, fg=hx(t["muted"])))
        foot.child(col(f"{k}_spacer", height=1))
        foot.child(button(f"{k}_cancel", "取消", width=84, height=30, font_size=12,
                          bg=hx(t["card"]), fg=hx(t["fg"]), radius=6))
        foot.child(button(f"{k}_ok", "确定", width=96, height=30, font_size=13,
                          bg=hx(t["accent"]), fg=hx(t["accent_fg"]), radius=6,
                          spans=[span(0, 9999, bold=True)]))
        card.child(foot)

        backdrop = El(f"{k}_backdrop", "column", bg=[0.0, 0.0, 0.0, 0.45], overlay=True)
        return [backdrop, card]

    def els(self):
        return self._els()

    # ---- open / close ----
    def _ids(self):
        return (f"{self.key}_backdrop", self.key)

    def show(self, app):
        self.open = True
        self.result = None
        self.selected.clear()
        self.path_text = self.cwd
        self.error = ""
        self._scan()
        if self.error and not self.view:
            for p in (os.path.expanduser("~"), os.getcwd(), os.path.abspath(os.sep)):
                if os.path.isdir(p):
                    self.cwd = p
                    self.path_text = p
                    self.error = ""
                    self._scan()
                    break
        self._sync(app, focus=f"{self.key}_path")

    def _sync(self, app, focus=None):
        _insert_overlays(app, self.parent, self._ids(), self._els(), f"{self.key}-sync")
        if focus:
            app.set_focus(focus)

    def cancel(self, app):
        self.result = []
        self._close(app)

    def _close(self, app):
        self.open = False
        _remove_overlays(app, self._ids(), f"{self.key}-close")
        try:
            app.set_focus(None)
        except Exception:
            pass

    def _finish(self, app, paths):
        self.result = list(paths)
        self._close(app)

    # ---- actions ----
    def confirm(self, app):
        if self.selected:
            self._finish(app, sorted(self.selected))
            return True
        raw = self.path_text.strip().strip('"')
        p = os.path.abspath(raw if os.path.isabs(raw) else os.path.join(self.cwd, raw)) if raw else ""
        if self.mode == "files":
            if p and os.path.isfile(p):
                self._finish(app, [p])
                return True
            if p and os.path.isdir(p):
                self._navigate(p)
                self._sync(app, focus=f"{self.key}_path")
                return False
            self.error = "请选择文件" if not self.error else self.error
            self._sync(app, focus=f"{self.key}_path")
            return False
        # folders: confirm the explicit path or, like the OS picker, the cwd
        if p and os.path.isdir(p):
            self._finish(app, [p])
            return True
        if os.path.isdir(self.cwd):
            self._finish(app, [self.cwd])
            return True
        self.error = "请选择文件夹"
        self._sync(app, focus=f"{self.key}_path")
        return False

    def _submit_path(self, app):
        raw = self.path_text.strip().strip('"')
        if not raw:
            self.error = "请输入路径"
            self._sync(app, focus=f"{self.key}_path")
            return
        p = os.path.abspath(raw if os.path.isabs(raw) else os.path.join(self.cwd, raw))
        if os.path.isdir(p):
            self._navigate(p)
            self._sync(app, focus=f"{self.key}_path")
        elif os.path.isfile(p) and self.mode == "files":
            self._finish(app, [p])
        else:
            self.error = f"路径不存在: {raw}"
            self._sync(app, focus=f"{self.key}_path")

    def _toggle(self, app, path):
        if path in self.selected:
            self.selected.discard(path)
        else:
            self.selected.add(path)
        self.error = ""
        self._sync(app, focus=f"{self.key}_ok" if self.selected else None)

    def handle(self, app, ev):
        """Route one interaction event; returns True when the dialog consumed it."""
        if not self.open:
            return False
        kind, eid = ev.get("type"), ev.get("id", "")
        k = self.key
        if kind == "key" and ev.get("key") == "escape":
            self.cancel(app)
            return True
        if kind == "change" and eid == f"{k}_path":
            self.path_text = ev.get("value", "")
            return True
        if kind == "submit" and eid == f"{k}_path":
            self.path_text = ev.get("value", "")
            self._submit_path(app)
            return True
        if kind != "click":
            return isinstance(eid, str) and eid.startswith(k)
        if eid in (f"{k}_cancel", f"{k}_close", f"{k}_backdrop"):
            self.cancel(app)
            return True
        if eid == f"{k}_ok":
            self.confirm(app)
            return True
        if eid == f"{k}_up":
            cur = self.cwd.rstrip("\\/")
            parent = os.path.dirname(cur) if cur else self.cwd
            if parent and os.path.normcase(parent) != os.path.normcase(self.cwd):
                self._navigate(parent)
                self._sync(app, focus=f"{k}_path")
            return True
        if eid.startswith(f"{k}_place_"):
            try:
                i = int(eid[len(k) + len("_place_"):])
            except ValueError:
                return True
            if 0 <= i < len(self.places):
                if self._navigate(self.places[i][1]):
                    self._sync(app, focus=f"{k}_path")
                else:
                    self._sync(app, focus=f"{k}_path")
            return True
        if eid.startswith(f"{k}_open_"):
            try:
                i = int(eid[len(k) + len("_open_"):])
            except ValueError:
                return True
            if 0 <= i < len(self.view) and self.view[i][2]:
                self._navigate(self.view[i][1])
                self._sync(app, focus=f"{k}_path")
            return True
        if eid.startswith(f"{k}_item_"):
            try:
                i = int(eid[len(k) + len("_item_"):])
            except ValueError:
                return True
            if 0 <= i < len(self.view):
                name, path, is_dir, _size = self.view[i]
                if is_dir and self.mode == "files":
                    self._navigate(path)
                    self._sync(app, focus=f"{k}_path")
                elif is_dir and self.mode == "folders":
                    self._toggle(app, path)
                elif not is_dir:
                    self._toggle(app, path)
            return True
        return True


def _fmt_size(n):
    try:
        n = float(n)
    except (TypeError, ValueError):
        return ""
    for unit in ("B", "KB", "MB", "GB"):
        if n < 1024 or unit == "GB":
            return f"{n:.0f} {unit}" if unit == "B" else f"{n:.1f} {unit}"
        n /= 1024.0
    return ""


MESSAGE_KINDS = {
    "info": ("●", "#216EEA"),
    "success": ("✓", "#15803D"),
    "warn": ("⚠", "#B45309"),
    "error": ("✗", "#C0392B"),
}


class MessageDialog:
    """In-canvas modal message box replacing OS MessageBox / Tk messagebox.

    `buttons` is a list of `(id, label, style)` (style: "primary" | "default" |
    "danger"). After a button click or Escape, `open` becomes False and
    `result` holds the button id ("cancel" for Escape / backdrop). Include
    `els()` in a rebuilt tree while `open` to keep it on screen across rebuilds.
    Theme keys (hex): bg, fg, muted, card, border, accent, accent_fg, danger,
    plus optional kind accents info / success / warn used for the head glyph.
    """
    DEFAULT_THEME = dict(bg="#FFFFFF", fg="#141E33", muted="#5B6678", card="#F4F6FA",
                         border="#D5DCE8", accent="#216EEA", accent_fg="#FFFFFF", danger="#C0392B",
                         info="#216EEA", success="#15803D", warn="#B45309")

    def __init__(self, key="msg", width=440, theme=None, parent="root"):
        self.key = key
        self.width = width
        self.t = dict(self.DEFAULT_THEME, **(theme or {}))
        self.parent = parent
        self.open = False
        self.result = None
        self.title = ""
        self.message = ""
        self.kind = "info"
        self.buttons = []
        self.dismissable = True

    def _ids(self):
        return (f"{self.key}_backdrop", self.key)

    def els(self):
        t, k = self.t, self.key
        hx = hex_color
        glyph, color = MESSAGE_KINDS.get(self.kind, MESSAGE_KINDS["info"])
        color = t.get("danger" if self.kind == "error" else self.kind, color)
        card = col(k, gap=0, padding=0, bg=hx(t["bg"]), radius=10,
                   width=self.width, overlay=True)
        head = row(f"{k}_head", height=46, gap=8, padding=11)
        head.child(text(f"{k}_icon", glyph, width=22, height=24, font_size=16, fg=hx(color)))
        head.child(text(f"{k}_title", self.title, height=24, font_size=15, fg=hx(t["fg"]),
                        spans=[span(0, 9999, bold=True)]))
        card.child(head)
        card.child(col(f"{k}_sep", height=1, bg=hx(t["border"])))
        body = col(f"{k}_body", gap=6, padding=14)
        for i, line in enumerate(str(self.message).split("\n")):
            body.child(text(f"{k}_line_{i}", line if line else " ", font_size=13,
                            fg=hx(t["fg"] if i == 0 else t["muted"]), wrap=True))
        card.child(body)
        foot = row(f"{k}_foot", height=52, gap=8, padding=10)
        foot.child(col(f"{k}_spacer", height=1))
        for bid, label, style in self.buttons:
            if style == "primary":
                bg, fg = t["accent"], t["accent_fg"]
            elif style == "danger":
                bg, fg = t["danger"], "#FFFFFF"
            else:
                bg, fg = t["card"], t["fg"]
            foot.child(button(f"{k}_btn_{bid}", label, width=92, height=32, font_size=13,
                              radius=7, bg=hx(bg), fg=hx(fg),
                              spans=[span(0, 9999, bold=True)] if style == "primary" else [],
                              tooltip=None))
        card.child(foot)
        backdrop = El(f"{k}_backdrop", "column", bg=[0.0, 0.0, 0.0, 0.45], overlay=True)
        return [backdrop, card]

    def show(self, app, title="提示", message="", kind="info", buttons=None,
             dismissable=True, insert=True):
        self.open = True
        self.result = None
        self.title = title
        self.message = message
        self.kind = kind if kind in MESSAGE_KINDS else "info"
        self.buttons = [((b[0], b[1], "default") if len(b) == 2 else tuple(b))
                        for b in (buttons or [("ok", "确定", "primary")])]
        self.dismissable = dismissable
        if insert:
            _insert_overlays(app, self.parent, self._ids(), self.els(), f"{self.key}-open")
            primary = next((b[0] for b in self.buttons if b[2] == "primary"),
                           self.buttons[-1][0] if self.buttons else None)
            if primary:
                app.set_focus(f"{self.key}_btn_{primary}")

    def close(self, app):
        self.open = False
        _remove_overlays(app, self._ids(), f"{self.key}-close")
        try:
            app.set_focus(None)
        except Exception:
            pass

    def _pick(self, app, bid):
        self.result = bid
        self.close(app)

    def handle(self, app, ev):
        """Route one interaction event; returns True when the dialog consumed it."""
        if not self.open:
            return False
        kind, eid = ev.get("type"), ev.get("id", "")
        k = self.key
        if kind == "key" and ev.get("key") == "escape" and self.dismissable:
            self._pick(app, "cancel")
            return True
        if kind == "click":
            if eid.startswith(f"{k}_btn_"):
                bid = eid[len(k) + len("_btn_"):]
                if any(b[0] == bid for b in self.buttons):
                    self._pick(app, bid)
                return True
            if eid in (k, f"{k}_backdrop"):
                if self.dismissable:
                    self._pick(app, "cancel")
                return True
        return isinstance(eid, str) and eid.startswith(k)
