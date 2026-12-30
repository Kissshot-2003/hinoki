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
#      force org.a11y.Status.IsEnabled=false (verified by reading it back)
#   2. run the pytest live-window smoke (worker-thread event loop)
#   3. build + launch the Rust window_smoke example with HINOKI_ATSPI_SMOKE=1.
#      Once it is running, force IsEnabled through a false -> true transition:
#      AccessKit's Unix adapter only reacts to property *changes* observed
#      after it subscribed, and setting true when it is already true emits
#      nothing. The example then requires ax_active() to become true within
#      15 s, the AX tree to have been pushed (Stats), and activation to survive
#      a patch. On failure the D-Bus property traffic and processes are dumped.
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
    string:org.a11y.Status string:IsEnabled variant:boolean:"$1" >/dev/null
}
is_enabled_now() {
  dbus-send --session --print-reply --dest=org.a11y.Bus /org/a11y/bus \
    org.freedesktop.DBus.Properties.Get \
    string:org.a11y.Status string:IsEnabled 2>/dev/null | grep -q 'boolean true'
}
dump_diagnostics() {
  echo "--- org.a11y.Status.IsEnabled now:" >&2
  dbus-send --session --print-reply --dest=org.a11y.Bus /org/a11y/bus \
    org.freedesktop.DBus.Properties.Get \
    string:org.a11y.Status string:IsEnabled >&2 || true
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
set_is_enabled false
if is_enabled_now; then
  echo "[atspi] ERROR: IsEnabled is still true after writing false" >&2
  dump_diagnostics
  exit 1
fi
echo "[atspi] bridge started (org.a11y.Status.IsEnabled=false)"

python -m pytest tests_py/test_live_window.py -q -s -k live_window_smoke

cargo build --release --locked --example window_smoke
# Once the example is up, force a false -> true transition: if the property is
# somehow already true, flip it to false first so the true write always emits
# PropertiesChanged while AccessKit is listening.
(
  sleep 5
  if is_enabled_now; then
    echo "[atspi] IsEnabled was already true; forcing a false -> true transition"
    set_is_enabled false
    sleep 0.5
  fi
  echo "[atspi] setting org.a11y.Status.IsEnabled=true"
  set_is_enabled true
) &
HINOKI_ATSPI_SMOKE=1 HINOKI_DEBUG=1 target/release/examples/window_smoke || {
  status=$?
  dump_diagnostics
  exit "$status"
}
kill "$MONITOR_PID" 2>/dev/null || true
