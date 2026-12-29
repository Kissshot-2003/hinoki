"""Shared pytest configuration for the Python binding test suite.

The tests import the built `hinoki` extension module (``hinoki.pyd`` in the
repository root) and the pure-Python helpers next to it (``hinoki_api.py``,
``mcp_server.py``). Run from the repository root:

    python -m pytest tests_py -q

Environment variables:
    HINOKI_HEADLESS_ONLY=1   skip tests marked ``live`` (real window / Win32 IME / UIA)
    HINOKI_SHOT_DIR=<dir>    where screenshot tests write regenerated PNGs
                             (default: pytest temporary directory)
"""
import os
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))


def pytest_collection_modifyitems(config, items):
    if os.environ.get("HINOKI_HEADLESS_ONLY"):
        skip_live = pytest.mark.skip(reason="live window / IME / UIA test skipped (HINOKI_HEADLESS_ONLY is set)")
        for item in items:
            if "live" in item.keywords:
                item.add_marker(skip_live)


@pytest.fixture(scope="session")
def shots_dir(tmp_path_factory):
    """Directory for regenerated screenshots (kept across tests in one run)."""
    configured = os.environ.get("HINOKI_SHOT_DIR")
    path = Path(configured) if configured else tmp_path_factory.mktemp("shots")
    if not path.is_absolute():
        path = ROOT / path
    path.mkdir(parents=True, exist_ok=True)
    return path
