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
#   1. start at-spi-bus-launcher + at-spi2-registryd on the session bus and
#      make sure org.a11y.Status.IsEnabled starts as false
#   2. run the pytest live-window smoke (worker-thread event loop)
#   3. build + launch the Rust window_smoke example with HINOKI_ATSPI_SMOKE=1,
#      then flip org.a11y.Status.IsEnabled to true while it is running:
#      AccessKit's Unix adapter activates its adapters on that property change
#      (setting it to true before the app starts is not observed). The example
#      then requires ax_active() to become true within 15 s and to survive a
#      patch.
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

set_is_enabled() {
  dbus-send --session --dest=org.a11y.Bus /org/a11y/bus \
    org.freedesktop.DBus.Properties.Set \
    string:org.a11y.Status string:IsEnabled variant:boolean:"$1" >/dev/null
}

"$ATSPI_LAUNCHER" --launch-immediately &
sleep 1
"$ATSPI_REGISTRY" &
sleep 1
set_is_enabled false
echo "[atspi] bridge started (org.a11y.Status.IsEnabled=false)"

python -m pytest tests_py/test_live_window.py -q -s -k live_window_smoke

cargo build --release --locked --example window_smoke
# Flip accessibility on a few seconds after launch, while the example waits for
# the AT-SPI activation.
(
  sleep 4
  set_is_enabled true
  echo "[atspi] org.a11y.Status.IsEnabled=true"
) &
HINOKI_ATSPI_SMOKE=1 HINOKI_DEBUG=1 target/release/examples/window_smoke
