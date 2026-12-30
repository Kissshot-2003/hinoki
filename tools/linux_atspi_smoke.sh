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
#      patch. On failure, the D-Bus property traffic and processes are dumped.
set -euo pipefail

LOG_DIR="${RUNNER_TEMP:-/tmp}/hinoki-atspi"
mkdir -p "$LOG_DIR"
SIGNALS="$LOG_DIR/property-changes.log"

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
  dbus-send --session --print-reply --dest=org.a11y.Bus /org/a11y/bus \
    org.freedesktop.DBus.Properties.Set \
    string:org.a11y.Status string:IsEnabled variant:boolean:"$1"
}
get_is_enabled() {
  dbus-send --session --print-reply --dest=org.a11y.Bus /org/a11y/bus \
    org.freedesktop.DBus.Properties.Get \
    string:org.a11y.Status string:IsEnabled
}
dump_diagnostics() {
  echo "--- org.a11y.Status.IsEnabled now:" >&2
  get_is_enabled >&2 || true
  echo "--- PropertiesChanged traffic captured by dbus-monitor:" >&2
  cat "$SIGNALS" >&2 || true
  echo "--- accessibility bus address:" >&2
  dbus-send --session --print-reply --dest=org.a11y.Bus /org/a11y/bus \
    org.a11y.Bus.GetAddress >&2 || true
  echo "--- processes:" >&2
  ps -ef | grep -E 'at-spi|dbus-daemon' | grep -v grep >&2 || true
  echo "--- accessibility service files:" >&2
  ls -l /usr/share/dbus-1/accessibility-services/ >&2 || true
}

dbus-monitor --session \
  "type='signal',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged',path='/org/a11y/bus'" \
  > "$SIGNALS" 2>&1 &
MONITOR_PID=$!

"$ATSPI_LAUNCHER" --launch-immediately &
sleep 1
"$ATSPI_REGISTRY" &
sleep 1
set_is_enabled false >/dev/null
echo "[atspi] bridge started (org.a11y.Status.IsEnabled=false)"

python -m pytest tests_py/test_live_window.py -q -s -k live_window_smoke

cargo build --release --locked --example window_smoke
# Flip accessibility on a few seconds after launch, while the example waits for
# the AT-SPI activation.
(
  sleep 5
  echo "[atspi] setting org.a11y.Status.IsEnabled=true"
  if ! set_is_enabled true >/dev/null; then
    echo "[atspi] ERROR: setting IsEnabled=true was rejected" >&2
  fi
) &
HINOKI_ATSPI_SMOKE=1 HINOKI_DEBUG=1 target/release/examples/window_smoke || {
  status=$?
  dump_diagnostics
  exit "$status"
}
kill "$MONITOR_PID" 2>/dev/null || true
