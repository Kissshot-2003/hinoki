"""Live-window tests: real wgpu window, GPU dirty-frame gating, multi-window,
Win32 IME gating, Windows UIA provider and incremental AccessKit pushes.

These open real windows and are skipped when ``HINOKI_HEADLESS_ONLY`` is set
(as in CI's headless job). Run them locally on Windows with::

    python -m pytest tests_py -m live

or run the whole suite without ``HINOKI_HEADLESS_ONLY``.
"""
import json
import sys
import time

import pytest

import hinoki
from hinoki_api import col, hex_color, patch, text
from hinoki_helpers import build_ui, new_app

pytestmark = pytest.mark.live


def _wait_until(predicate, timeout=4.0, interval=0.05):
    deadline = time.time() + timeout
    while time.time() < deadline:
        if predicate():
            return True
        time.sleep(interval)
    return predicate()


def test_live_window_smoke_draws_and_reacts():
    """Cross-platform real-window smoke (also run under Xvfb on Linux CI):
    create a real window through the GPU path, report the adapter, wait for
    rendered frames, patch the tree and wait for another frame, then stop."""
    app = new_app()
    assert app.adapter_info() == "", "adapter_info must be empty before start"
    app.start()
    try:
        assert _wait_until(lambda: app.adapter_info() != "", 8.0), "window never initialized a GPU adapter"
        adapter = app.adapter_info()
        assert _wait_until(lambda: app.draw_count() >= 1, 20.0), f"window never drew a frame ({adapter})"
        first = app.draw_count()
        prims = app.prim_count()
        assert prims > 20, f"GPU instanced pass produced too few prims: {prims} ({adapter})"

        app.apply_patch(patch("smoke-1", {"op": "set_label", "id": "title", "label": "smoke ok"}))
        assert _wait_until(lambda: app.draw_count() > first, 15.0), "no redraw after patch"
        second = app.draw_count()

        app.apply_patch(patch("smoke-2", {"op": "set_label", "id": "subtitle", "label": "second"}))
        assert _wait_until(lambda: app.draw_count() > second, 15.0), "no redraw after second patch"
        third = app.draw_count()
        print(f"[window-smoke] adapter: {adapter} | prims: {prims} | draws: {first} -> {second} -> {third}")
    finally:
        app.stop()
    assert _wait_until(lambda: not app.is_running(), 8.0), "window did not stop"


def test_live_window_dirty_frame_gating():
    app = new_app()
    app.start()
    try:
        assert _wait_until(lambda: app.draw_count() > 0, 4.0), "window never drew a frame"
        c0 = app.draw_count()
        prims = app.prim_count()
        assert prims > 20, f"GPU SDF instanced pass not active: {prims} prims"
        time.sleep(1.0)
        c1 = app.draw_count()
        assert c1 == c0, f"idle redraw: {c0} -> {c1}"
        app.apply_patch(patch("t4", {"op": "set_label", "id": "title", "label": "按需重绘生效"}))
        time.sleep(0.5)
        c2 = app.draw_count()
        assert c2 == c1 + 1, f"expected exactly 1 redraw: {c1} -> {c2}"
    finally:
        app.stop()


def test_live_multi_window_share_event_loop_and_close_cleanly():
    app = new_app()
    app.start()
    try:
        assert _wait_until(lambda: app.draw_count() > 0, 4.0), "first window never drew"
        app2 = hinoki.App()
        app2.set_tree(col("root2", padding=10, bg=hex_color("#E8F0E8")).child(text("t2", "第二个窗口", font_size=20)).to_json())
        app2.start()
        try:
            assert _wait_until(lambda: app2.draw_count() > 0, 4.0), "second window never drew"
            app2.apply_patch(patch("t-2", {"op": "set_label", "id": "t2", "label": "第二窗口已更新"}))
            time.sleep(0.5)
            assert app2.draw_count() > 1, "second window did not redraw after patch"
        finally:
            app2.stop()
        assert _wait_until(lambda: not app2.is_running(), 4.0), "second window did not stop"
        time.sleep(0.3)
        assert app.is_running(), "first window must survive the second one closing"
    finally:
        app.stop()


@pytest.mark.skipif(sys.platform != "win32", reason="Win32 IME check requires Windows")
def test_live_win32_ime_enable_disable_gating():
    import ctypes
    from ctypes import wintypes

    app = new_app()
    app.start()
    try:
        assert _wait_until(lambda: app.draw_count() > 0, 4.0), "window never drew"
        u32 = ctypes.windll.user32
        u32.FindWindowW.restype = wintypes.HWND
        u32.FindWindowW.argtypes = [wintypes.LPCWSTR, wintypes.LPCWSTR]
        u32.SendMessageW.restype = ctypes.c_ssize_t
        u32.SendMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
        hwnd = 0
        deadline = time.time() + 3.0
        while time.time() < deadline and not hwnd:
            hwnd = u32.FindWindowW(None, "Hinoki · Rust wgpu + Python")
            if not hwnd:
                time.sleep(0.05)
        assert hwnd, "window not found for IME check"

        app.set_focus("username")
        time.sleep(0.2)
        u32.SendMessageW(hwnd, 0x010D, 0, 0)  # WM_IME_STARTCOMPOSITION
        assert _wait_until(lambda: json.loads(app.ime_state())["active"] is True, 3.0), (
            "IME was not enabled on focused input"
        )
        app.set_focus(None)
        time.sleep(0.2)
        assert json.loads(app.ime_state())["active"] is False, "IME was not disabled on focus loss"
    finally:
        app.stop()


@pytest.mark.skipif(sys.platform != "win32", reason="UIA provider check requires Windows")
def test_live_windows_uia_provider_and_incremental_ax_push():
    import ctypes
    from ctypes import wintypes

    app = new_app()
    app.start()
    try:
        assert _wait_until(lambda: app.draw_count() > 0, 4.0), "window never drew"
        u32 = ctypes.windll.user32
        u32.FindWindowW.restype = wintypes.HWND
        u32.FindWindowW.argtypes = [wintypes.LPCWSTR, wintypes.LPCWSTR]
        hwnd = u32.FindWindowW(None, "Hinoki · Rust wgpu + Python")
        assert hwnd, "window not found for UIA check"
        uia = ctypes.windll.uiautomationcore
        uia.UiaHasServerSideProvider.restype = wintypes.BOOL
        uia.UiaHasServerSideProvider.argtypes = [wintypes.HWND]
        assert bool(uia.UiaHasServerSideProvider(hwnd)) is True, "no UIA server-side provider"
        assert _wait_until(lambda: app.ax_active() is True, 3.0), "AccessKit tree was not activated by UIA"
        assert len(json.loads(app.ax_tree())) >= 10

        # Incremental AX push: one small patch sends a fraction of the tree.
        before = json.loads(app.ax_update_stats())
        app.apply_patch(patch("ax-inc", {"op": "set_label", "id": "title", "label": "增量 AX 推送"}))
        after = before
        deadline = time.time() + 2.0
        while time.time() < deadline:
            after = json.loads(app.ax_update_stats())
            if 1 <= after["sent_last"] < after["nodes"]:
                break
            time.sleep(0.05)
        assert after["sent_total"] > before["sent_total"], (before, after)
        assert 1 <= after["sent_last"] < after["nodes"], after
    finally:
        app.stop()
