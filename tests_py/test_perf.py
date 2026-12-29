"""Performance budget smoke test.

``App.bench_build`` measures the mean milliseconds per display-list build
(layout + cached shaping + primitive emission, no rasterization or GPU). The
budget is deliberately generous because CI runners are slow and shared; it
catches order-of-magnitude regressions. The measured value is printed so it can
be compared across runs (search CI logs for ``[perf]``).
"""
import hinoki
from hinoki_api import button, col, text

BENCH_WIDTH = 960
BENCH_HEIGHT = 640
BENCH_ITERS = 5
# Budget in milliseconds per build. Measured baseline on a GitHub
# windows-latest runner: ~0.03 ms/build (run #50, 2026-12-29). The budget keeps
# ~70x headroom for slow/shared runners while still catching order-of-magnitude
# regressions. Tighten it only with fresh CI measurements.
MAX_MS_PER_BUILD = 2.0


def _bench_tree_json():
    body = col("root", padding=16, gap=8)
    for i in range(40):
        body = body.child(text(f"t{i}", f"Row {i}: performance budget sample text"))
    body = body.child(button("ok", "OK"))
    return body.to_json()


def test_display_list_build_stays_within_budget():
    app = hinoki.App()
    app.set_tree(_bench_tree_json())
    ms = app.bench_build(BENCH_WIDTH, BENCH_HEIGHT, BENCH_ITERS)
    print(f"[perf] bench_build {BENCH_WIDTH}x{BENCH_HEIGHT} x{BENCH_ITERS}: {ms:.3f} ms/build (budget {MAX_MS_PER_BUILD} ms)")
    assert ms == ms and ms >= 0.0, f"bench_build returned {ms}"
    assert ms < MAX_MS_PER_BUILD, f"display-list build too slow: {ms:.3f} ms > {MAX_MS_PER_BUILD} ms budget"


def test_repeated_dump_tree_and_hit_test_do_not_relayout():
    # Companion invariant to the timing budget: read-only queries must reuse
    # the cached layout (no hidden O(n) relayout per query).
    app = hinoki.App()
    app.set_tree(_bench_tree_json())
    app.dump_tree(False)
    n = app.layout_count()
    for _ in range(50):
        app.dump_tree(False)
        app.hit_test(10, 10)
    assert app.layout_count() == n, f"read-only queries relaid out: {n} -> {app.layout_count()}"
