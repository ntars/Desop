#!/bin/bash
cd /Users/ntars/Documents/Github/Desop
run() {
  local id="$1"; shift
  local out rc
  out=$(eval "$@" 2>&1); rc=$?
  printf "%-6s EXIT=%-3s " "$id" "$rc"
  if [ -n "$out" ]; then printf "%s" "$out" | tail -n 2 | tr '\n' ' ' | cut -c1-130; fi
  printf "\n"
}
echo "=== M0 ==="
run D0.1 'python3 -c "import json;d=json.load(open(\"docs/DECISIONS.json\"));assert any(x[\"id\"]==\"D-0001\" for x in d[\"items\"])"'
run D0.2 'test -d attic/go-2026-11/cmd/desop && test ! -d internal'
run D0.3 'grep -q "python3 -m venv" docs/BUILD.md && ! grep -q "go build" docs/BUILD.md'
run D0.4 '! grep -q "go build" scripts/build.sh'
run D0.5 'python3 -c "import desop;assert desop.__version__==open(\"VERSION\").read().strip()"'
run D0.6 '! grep -q "macOS desktop layer" desop/cli.py'
run D0.7 '.venv/bin/python tools/docs_guard.py >/dev/null'
echo "=== M1 ==="
run D1.1 'test -x tools/dev_bootstrap.sh'
run D1.2 '.venv/bin/python -m pytest tests/test_layout.py -q'
run D1.3 '.venv/bin/python -m pytest tests/test_config.py -q'
run D1.4 '.venv/bin/python -m pytest tests/test_models.py -q'
run D1.5 '.venv/bin/python -m pytest tests/test_tokens.py -q'
run D1.6 '.venv/bin/python -m pytest tests/test_layout.py tests/test_config.py tests/test_models.py -q --cov=desop.layout --cov=desop.config --cov=desop.models --cov-fail-under=85'
echo "=== M2 ==="
run D2.1 '.venv/bin/python -m pytest tests/test_services.py -q'
run D2.2 '.venv/bin/python -m pytest tests/test_persistence.py -q'
run D2.3 '.venv/bin/python -m pytest tests/test_api_server.py -q'
run D2.4 '.venv/bin/python -m pytest tests/test_cli.py -q'
run D2.5 '.venv/bin/python -m pytest tests/test_island.py -q'
run D2.6 '.venv/bin/python -m pytest tests/test_resolver.py -q'
echo "=== M3 ==="
run D3.1 'QT_QPA_PLATFORM=offscreen .venv/bin/python -m pytest tests/test_gui_smoke.py -q'
run D3.2 '.venv/bin/python -m pytest tests/test_dpi.py -q'
run D3.3 'QT_QPA_PLATFORM=offscreen .venv/bin/python -m pytest tests/test_tray.py -q'
run D3.4 '.venv/bin/python -m pytest tests/test_logging.py -q'
run D3.5 '.venv/bin/python -m pytest tests/test_logging.py -q -k rotate'
run D3.6 '.venv/bin/python -m pytest tests/test_config.py -q -k corrupt'
run D3.7 '.venv/bin/python -m pytest tests/test_singleton.py -q'
echo "=== M4 ==="
run D4.1 'grep -q "desop/__main__.py" desop.spec'
run D4.2 'test $(ls -d release/desop-* 2>/dev/null | wc -l) -le 1'
run D4.3 '.venv/bin/python tools/release.py --target win-x64 --check'
run D4.5 'grep -qE "desop(\.exe)? status" scripts/acceptance.ps1'
run D4.6 'test -s .github/workflows/ci.yml'
echo "=== M5 ==="
run D5.1 'test -s docs/SUPPORT.md'
run D5.2 'test -s docs/KNOWN-ISSUES.md'
run D5.3 'head -5 CHANGELOG.md | grep -q "## \[$(cat VERSION)\]"'
run D5.4 'grep -qi "startup" scripts/uninstall.ps1'
echo "=== M6 ==="
run D6.1 'grep -q "S0" docs/SUPPORT.md'
run D6.2 '.venv/bin/python -m pytest tests/test_doctor_bundle.py -q'
run D6.3 '.venv/bin/python -m pytest tests/test_updater.py -q'
run D6.4 '.venv/bin/python -m pytest tests/test_migrate.py -q'
run D6.5 'test -s docs/DEPRECATIONS.md'
