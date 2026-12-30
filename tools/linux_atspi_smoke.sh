#!/usr/bin/env bash
# Real-window smoke on Linux with the AT-SPI accessibility bridge enabled.
#
# Must be started inside an X display (xvfb-run) and a private D-Bus session
# (dbus-run-session), e.g.:
#
#   xvfb-run -a -s "-screen 0 1280x1024x24" \
#     dbus-run-session -- bash tools/linux_atspi_smoke.sh
#
# Steps:
#   1. start at-spi-bus-launcher + at-spi2-registryd on the session bus
#   2. mark org.a11y.Status.IsEnabled = true (AccessKit's Unix adapter activates
#      only when the AT-SPI bridge is enabled)
#   3. run the pytest live-window smoke (worker-thread event loop)
#   4. run the Rust window_smoke example with HINOKI_ATSPI_SMOKE=1: in addition
#      to adapter/frames/patches it requires AccessKit to answer the AT-SPI
#      InitialTreeRequested (ax_active becomes true) and stay active after a patch.
set -euo pipefail

ATSPI_LAUNCHER="$(command -v at-spi-bus-launcher || true)"
if [ -z "$ATSPI_LAUNCHER" ]; then
  ATSPI_LAUNCHER="/usr/libexec/at-spi-bus-launcher"
fi
ATSPI_REGISTRY="$(command -v at-spi2-registryd || true)"
if [ -z "$ATSPI_REGISTRY" ]; then
  ATSPI_REGISTRY="/usr/libexec/at-spi2-registryd"
fi
if [ ! -x "$ATSPI_LAUNCHER" ] || [ ! -x "$ATSPI_REGISTRY" ]; then
  echo "AT-SPI daemons not found (need the at-spi2-core package)" >&2
  exit 1
fi

"$ATSPI_LAUNCHER" --launch-immediately &
sleep 1
"$ATSPI_REGISTRY" &
sleep 1
dbus-send --session --dest=org.a11y.Bus /org/a11y/bus \
  org.freedesktop.DBus.Properties.Set \
  string:org.a11y.Status string:IsEnabled variant:boolean:true
echo "[atspi] bridge started; org.a11y.Status.IsEnabled=true"

python -m pytest tests_py/test_live_window.py -q -s -k live_window_smoke

HINOKI_ATSPI_SMOKE=1 HINOKI_DEBUG=1 cargo run --release --locked --example window_smoke
