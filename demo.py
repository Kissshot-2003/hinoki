"""Hinoki v3 demo: declarative UI + AI protocol + IME + dirty-frame rendering."""
import json
import time

import hinoki
from hinoki_api import (
    button, checkbox, col, hex_color, input as inp, link, patch, progress, radio, row,
    scroll, slider, switch, text, textarea,
)

task_items = [
    button(f"task_{i}", f"任务 {i + 1}：评审配置 {i + 1}", height=32, radius=6,
           bg=hex_color("#EEF4FF"), fg=hex_color("#1F2A40"))
    for i in range(15)
]


ui = (
    col("root", padding=24, gap=12, bg=hex_color("#F4F6FA"))
    .child(text("title", "Hinoki · Rust wgpu + Python", font_size=22, height=34, fg=hex_color("#141E33")))
    .child(text("subtitle", "UI 即数据：语义树 = 无障碍树 = AI 检查树", font_size=14, fg=hex_color("#4B5870")))
    .child(
        col("card", padding=16, gap=10, bg=hex_color("#FFFFFF"), radius=10)
        .child(text("card_title", "AI 可读写同一棵语义树", font_size=16, fg=hex_color("#1F2A40")))
        .child(inp("username", "洛橙", width=240, fg=hex_color("#141E33")))
        .child(checkbox("agree", "启用 AI 自动操作", checked=True, fg=hex_color("#1F2A40")))
        .child(slider("volume", 65, width=240))
        .child(progress("progress", 65, width=240, height=14,
                        bg=hex_color("#E3E8F0"), fg=hex_color("#216EEA")))
        .child(
            row("mode_row", gap=12)
            .child(radio("mode_a", "简洁模式", selected=True))
            .child(radio("mode_b", "详细模式"))
        )
        .child(switch("dark_mode", "夜间模式", checked=False))
        .child(link("docs_link", "查看文档"))
        .child(
            row("actions", gap=10)
            .child(button("btn_primary", "确认", width=120, bg=hex_color("#216EEA"), fg=hex_color("#FFFFFF"), radius=8))
            .child(button("btn_cancel", "取消", width=120, bg=hex_color("#E5E9F2"), fg=hex_color("#33415C"), radius=8))
        )
    )
    .child(button("btn_hello", "点击我", width=180, bg=hex_color("#216EEA"), fg=hex_color("#FFFFFF"), radius=8,
                  tooltip="AI 也可以通过 apply_patch 触发我"))
    .child(
        row("bottom_row", gap=16)
        .child(scroll("task_list", height=150, width=300, padding=8, gap=6, bg=hex_color("#FFFFFF"), radius=8, cull=True)
               .child(*task_items))
        .child(textarea("notes", "多行文本：支持选区、Shift 扩展、Ctrl+A/C/X/V\n点击拖选或直接用键盘编辑", height=150, width=320, fg=hex_color("#141E33")))
    )
)

app = hinoki.App()
app.start_trace("trace.jsonl")
app.set_tree(ui.to_json())
app.start()
time.sleep(0.6)


print("=== AI 读取：token 预算视图 (inspect) ===")
print(app.inspect(320, 5))

print("=== 差量同步 (diff_tree -> apply_patch) ===")
print("initial:", app.diff_tree())
print(
    app.apply_patch(
        patch(
            "tx-1",
            {"op": "set_label", "id": "title", "label": "Hinoki · AI 已接管界面"},
            {"op": "set_value", "id": "volume", "value": "88"},
            {"op": "set_bg", "id": "btn_hello", "bg": hex_color("#0D9488")},
            {
                "op": "insert",
                "parent": "card",
                "index": 1,
                "node": {
                    "id": "ai_note",
                    "role": "text",
                    "label": "这一行由 AI patch 插入",
                    "font_size": 14,
                    "fg": hex_color("#0D9488"),
                },
            },
        )
    )
)
print("diff:", app.diff_tree())

print("=== 失败事务自动回滚 ===")
try:
    app.apply_patch(
        patch(
            "tx-bad",
            {"op": "set_label", "id": "title", "label": "不该生效"},
            {"op": "set_label", "id": "not_exists", "label": "x"},
        )
    )
except ValueError as e:
    print("rejected:", e)
print("title 保持:", json.loads(app.dump_tree(True))["children"][0]["label"])

print("=== 脚本化输入 + trace 录制 ===")
print(app.apply_patch(patch("tx-click", {"op": "click", "id": "btn_primary"})))
print("events:", app.events())

print("=== 中文 IME 组合态（preedit 不下发，commit 才写入）===")
app.set_focus("username")
app.simulate_ime("enabled")
app.simulate_ime("preedit", "nan", (0, 3))
print("ime_state:", app.ime_state())
app.simulate_ime("commit", "南京")
by_id = {n["id"]: n for n in json.loads(app.dump_tree(True))["children"][2]["children"]}
print("username:", by_id["username"]["value"])
app.simulate_ime("disabled")

print("=== AccessKit：同一棵树的 UIA 投影 + ActionRequested 回送 ===")
ax = {n["id"]: n for n in json.loads(app.ax_tree())}
print("roles:", {k: ax[k]["role"] for k in ("username", "agree", "volume", "btn_primary")})
app.simulate_ax_action("set_value", "username", "AX 写入")
app.simulate_ax_action("click", "agree")
app.simulate_ax_action("increment", "volume")
print("events:", app.events())
print("ax_active (UIA client):", app.ax_active())

print("=== 文本选区 + 滚动容器 ===")
app.set_selection("notes", 0, 4)
print("selection:", app.selection_state("notes"))
app.simulate_ax_action("set_text_selection", "username", "0:2")
print("AX 选区:", app.selection_state("username"))
app.scroll_to("task_list", 60)
app.ensure_visible("task_0")  # 自动滚回顶部
app.scroll_by("task_list", 36)
print("scroll_y:", [n for n in json.loads(app.dump_tree(True))["children"][-1]["children"] if n["id"] == "task_list"][0]["scroll_y"])
app.stop_trace()

print("=== Headless PNG（与窗口同源帧缓冲）===")
app.render_png("screenshot.png", 960, 640)
print("saved: screenshot.png")

print("=== 确定性 trace 回放 ===")
app2 = hinoki.App()
print("replay:", app2.replay("trace.jsonl"))
assert app2.dump_tree(True) == app.dump_tree(True)
print("replay matches live tree: True")

# 弹簧动画是时间驱动的树变更，不进入 trace/replay（需要确定性时用 patch 设值）
print("=== 弹簧动画：按钮宽度 180 -> 260 ===")
app.animate("btn_hello", "width", 260)

print("\n窗口已打开。点击输入框/复选框/滑块试试；空闲时零重绘，draw_count 可用 pad 观察。")
try:
    while app.is_running():
        ev = json.loads(app.events())
        if ev:
            print("event:", ev)
        time.sleep(0.25)
except KeyboardInterrupt:
    app.stop()
