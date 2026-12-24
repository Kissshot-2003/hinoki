"""Rune-style declarative element builder for Hinoki (Python side)."""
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
            "password": kw.get("password", False),
            "scroll_y": kw.get("scroll_y", 0.0),
            "cull": kw.get("cull", False),
            "tooltip": kw.get("tooltip"),
            "image": kw.get("image"),
            "spans": list(kw.get("spans", [])),
            "wrap": kw.get("wrap", False),
            "overlay": kw.get("overlay", False),
            "anchor": kw.get("anchor"),
            "min_width": kw.get("min_width"),
            "max_width": kw.get("max_width"),
            "columns": kw.get("columns"),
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
