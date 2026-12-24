"""Hinoki 实用示例：任务清单。

- 深色主题（Theme token 解析为节点数据）
- 事件驱动的局部 patch（新增/勾选只改相关节点，不重建整树、不丢焦点）
- 滚动列表开启节点级虚拟化（cull=True）
- 添加任务时对进度徽章做弹簧动画

运行：python demo_app.py（需要先编译 hinoki.pyd）
"""
import json
import time

import hinoki
from hinoki_api import (
    DARK_THEME, Dropdown, Toast, button, checkbox, col, divider, find_node, hex_color,
    input as inp, menu, patch, progress, row, scroll, text,
)

T = DARK_THEME


def make_task(i, label):
    return {"id": i, "label": label, "done": False}


def task_node(t, pad=8):
    return (
        col(f"task_{t['id']}", padding=pad, gap=4,
            bg=hex_color(T._t("card_alt")), radius=8)
        .child(checkbox(f"done_{t['id']}", t["label"], checked=t["done"], fg=hex_color(T._t("fg"))))
    )


def counts(items):
    done = sum(1 for t in items if t["done"])
    return f"共 {len(items)} 项 · 已完成 {done}"


def percent(items):
    if not items:
        return 0
    return round(100 * sum(1 for t in items if t["done"]) / len(items))


def build(items, prio_el):
    root = T.root("root").child(T.text("title", "Hinoki 任务清单", variant="h1", height=34))
    root.child(
        row("add_row", gap=10)
        .child(T.input("new_task", "", width=380))
        .child(T.button("add_btn", "添加", width=88))
        .child(T.button("toggle_all", "全部完成", variant="secondary", width=104))
        .child(prio_el)
    )
    root.child(
        scroll("list", height=240, width=600, padding=10, gap=8,
               bg=hex_color(T._t("card")), radius=10, cull=True)
        .child(*[task_node(t) for t in items])
    )
    root.child(divider("sep"))
    root.child(
        row("status", gap=12)
        .child(T.text("count", counts(items), variant="small", width=220))
        .child(progress("progress", percent(items), width=200, height=16,
                        bg=hex_color("#243044"), fg=hex_color(T._t("primary"))))
    )
    return root


class Session:
    """Applies user events to the item model and patches only what changed."""

    def __init__(self, app, items):
        self.app = app
        self.items = items
        self.menu_target = None
        self.toast = Toast(ttl=2.0)
        self.priority = Dropdown(
            "prio", ["高", "中", "低"], width=110, placeholder="优先级",
            button_kw={"bg": hex_color("#243044"), "fg": hex_color("#E6EAF2"), "radius": 8},
        )
        self.app.set_tree(build(items, self.priority.el()).to_json())

    def find(self, node_id):
        stack = [json.loads(self.app.dump_tree(False))]
        while stack:
            n = stack.pop()
            if n["id"] == node_id:
                return n
            stack.extend(n.get("children", []))
        return None

    def handle(self, ev):
        if self.priority.handle(self.app, ev):
            return
        kind, eid = ev.get("type"), ev.get("id", "")
        if kind == "context":
            tid = eid
            if tid.startswith("done_"):
                tid = f"task_{tid.split('_')[1]}"
            if tid.startswith("task_"):
                self.open_task_menu(tid, int(ev["x"]), int(ev["y"]))
            return
        if kind == "click":
            if eid == "menu_delete":
                self.delete_task(self.menu_target)
                self.close_menu()
                return
            if eid == "menu_close":
                self.close_menu()
                return
            if self.menu_target is not None:
                self.close_menu()
        if kind == "submit" and eid == "new_task":
            self.add(ev.get("value", ""))
        elif kind == "click" and eid == "add_btn":
            self.add(self.find("new_task")["value"])
        elif kind == "click" and eid == "toggle_all":
            target = "0" if all(i["done"] for i in self.items) else "1"
            for i in self.items:
                i["done"] = target == "1"
            if self.items:
                self.app.apply_patch(patch("toggle-all", *[
                    {"op": "set_value", "id": f"done_{i['id']}", "value": target}
                    for i in self.items
                ]))
            self.sync_status()
        elif kind == "change" and eid.startswith("done_"):
            iid = int(eid.split("_")[1])
            for i in self.items:
                if i["id"] == iid:
                    i["done"] = ev.get("value") == "1"
            self.sync_status()

    def add(self, label):
        label = (label or "").strip()
        if not label:
            return
        if self.priority.selected:
            label = f"[{self.priority.selected}] {label}"
        iid = max([i["id"] for i in self.items], default=0) + 1
        t = make_task(iid, label)
        self.items.append(t)
        self.app.apply_patch(patch(
            "add-task",
            {"op": "insert", "parent": "list", "node": task_node(t, pad=0).data},
            {"op": "set_value", "id": "new_task", "value": ""},
            {"op": "set_label", "id": "count", "label": counts(self.items)},
            {"op": "set_value", "id": "progress", "value": str(percent(self.items))},
        ))
        # The new row springs its padding open instead of popping in.
        self.app.animate(f"task_{iid}", "padding", 8.0)
        self.toast.show(self.app, f"已添加：{label}")

    def tick(self, dt):
        self.toast.tick(self.app, dt)

    def sync_status(self):
        self.app.apply_patch(patch(
            "status",
            {"op": "set_label", "id": "count", "label": counts(self.items)},
            {"op": "set_value", "id": "progress", "value": str(percent(self.items))},
        ))

    # --- right-click context menu (overlay layer) ---

    def open_task_menu(self, tid, x, y):
        self.close_menu()
        m = menu("task_menu",
                 button("menu_delete", "删除任务", width=140),
                 button("menu_close", "关闭", width=140),
                 x=x, y=y, width=148)
        self.menu_target = tid
        n = len((find_node(self.app, "root") or {}).get("children", []))
        self.app.apply_patch(patch("open-menu",
            {"op": "insert", "parent": "root", "index": n, "node": m.data}))

    def close_menu(self):
        if find_node(self.app, "task_menu") is not None:
            self.app.apply_patch(patch("close-menu", {"op": "remove", "id": "task_menu"}))
        self.menu_target = None

    def delete_task(self, tid):
        if not tid:
            return
        self.items = [i for i in self.items if f"task_{i['id']}" != tid]
        self.app.apply_patch(patch("delete-task", {"op": "remove", "id": tid}))
        self.sync_status()


def main():
    app = hinoki.App()
    items = [make_task(1, "评审 Hinoki 架构"), make_task(2, "验证中文输入"), make_task(3, "写 MCP 工具")]
    sess = Session(app, items)
    app.start()
    try:
        while app.is_running():
            for ev in json.loads(app.events()):
                sess.handle(ev)
            sess.tick(0.1)
            time.sleep(0.1)
    except KeyboardInterrupt:
        app.stop()


if __name__ == "__main__":
    main()
