import json
import hinoki
from hinoki_api import patch
from demo_app import Session, make_task, build, counts, percent

app = hinoki.App()
items = [make_task(1, "评审 Hinoki 架构"), make_task(2, "验证中文输入"), make_task(3, "写 MCP 工具")]
sess = Session(app, items)

def drain():
    for ev in json.loads(app.events()):
        sess.handle(ev)

# 1) 真实编辑路径：聚焦输入框、键入中文、Enter 提交
app.set_focus("new_task")
app.edit_key("insert", "买牛奶")
app.edit_key("enter")
drain()
assert len(items) == 4 and items[-1]["label"] == "买牛奶", items[-1]
assert sess.find("new_task")["value"] == "", "input must be cleared after submit"

# 2) 点击事件路径（窗口鼠标走的就是这条）：click add_btn
app.apply_patch(patch("click-add", {"op": "click", "id": "add_btn"}))
drain()
assert len(items) == 4, "empty input must not add a task"

# 3) 勾选一项 -> change 事件 -> 状态栏更新
app.apply_patch(patch("check", {"op": "set_value", "id": "done_2", "value": "1"}))
drain()
assert items[1]["done"] is True
assert "已完成 1" in sess.find("count")["label"], sess.find("count")["label"]

# 4) 全部完成
app.apply_patch(patch("click-all", {"op": "click", "id": "toggle_all"}))
drain()
assert all(i["done"] for i in items)
app.apply_patch(patch("click-all2", {"op": "click", "id": "toggle_all"}))
drain()
assert not any(i["done"] for i in items)

# 5) 长列表 + 虚拟化：再加 60 项
for i in range(60):
    sess.add(f"批量任务 {i}")
assert len(sess.find("list")["children"]) == 64
sem = sess.find("list")["children"]
assert any(c.get("culled") for c in sem), "off-screen rows should be culled"
assert not sem[0].get("culled"), "first row is visible"
app.scroll_to("list", 99999)
sem = sess.find("list")["children"]
assert sem[-1].get("culled") is None, "last row visible at the bottom"
assert sem[0].get("culled") is True, "first row culled at the bottom"

# 6) undo/redo 在真实编辑路径上
app.set_focus("new_task")
app.edit_key("insert", "abc")
app.edit_key("z", ctrl=True)
assert sess.find("new_task")["value"] == "", sess.find("new_task")["value"]
app.edit_key("y", ctrl=True)
assert sess.find("new_task")["value"] == "abc"

# 7) 弹簧动画推进
ticked = 0
while app.tick_animations(1 / 60) > 0:
    ticked += 1
    if ticked > 500: raise AssertionError("animation never settled")
assert ticked > 0

# 8) 截图 + AX（动画把行撑高后重新滚到底，保证尾部行可见）
app.scroll_to("list", 99999)
app.render_png("demo_app.png", 960, 640)
ax = {n["id"]: n for n in json.loads(app.ax_tree())}
assert ax["done_64"]["role"] == "CheckBox", ax["done_64"]["role"]
assert "done_1" not in ax, "culled rows must be pruned from AX too"
assert ax["new_task"]["role"] == "TextInput"

# 9) 右键菜单工作流（context 事件由窗口层产生，这里注入同一事件）
sess.handle({"type": "context", "id": "task_5", "x": 120, "y": 200})
assert sess.find("task_menu") is not None, "context menu overlay should open"
app.apply_patch(patch("menu-del", {"op": "click", "id": "menu_delete"}))
drain()
assert sess.find("task_5") is None, "task row should be deleted"
assert sess.find("task_menu") is None, "menu overlay should close"
print("AX nodes:", len(ax), "| culled rows:", sum(1 for c in sess.find("list")["children"] if c.get("culled")))
print("ALL PRACTICALITY CHECKS PASS")

