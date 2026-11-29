#!/bin/bash
# Full gate verification — every task-card acceptance command, one-shot.
# Manual says "完成不是自评": each card's exact acceptance command is run here.
cd /Users/ntars/Documents/Github/Desop || exit 1
export QT_QPA_PLATFORM=offscreen
V=$(cat VERSION)
P=.venv/bin/python
PASS=0; FAIL=0
run() {
  local id="$1"; shift
  "$@" >/tmp/gate_final_$$.log 2>&1
  local e=$?
  if [ "$e" -eq 0 ]; then printf '%-6s EXIT=0  OK\n' "$id"; PASS=$((PASS+1));
  else printf '%-6s EXIT=%s  FAIL: %s\n' "$id" "$e" "$(tail -1 /tmp/gate_final_$$.log)"; FAIL=$((FAIL+1)); fi
}
# M0
run D0.1 test -f docs/DECISIONS.json
run D0.2 test -d attic/go-2026-11/cmd/desop
run D0.3 grep -q "python3 -m venv" docs/BUILD.md
run D0.4 sh -c '! grep -q "go build" scripts/build.sh'
run D0.5 "$P" -c "import desop; assert desop.__version__ == open('VERSION').read().strip()"
run D0.6 sh -c '! grep -qi "macOS desktop layer" desop/cli.py'
run D0.7 "$P" tools/docs_guard.py
# M1
run D1.1 test -x tools/dev_bootstrap.sh
run D1.2 "$P" -m pytest tests/test_layout.py -q
run D1.3 "$P" -m pytest tests/test_config.py -q
run D1.4 "$P" -m pytest tests/test_models.py -q
run D1.5 "$P" -m pytest tests/test_tokens.py -q
run D1.6 "$P" -m pytest tests/test_layout.py tests/test_config.py tests/test_models.py -q --cov=desop.layout --cov=desop.config --cov=desop.models --cov-fail-under=85
# M2
run D2.1 "$P" -m pytest tests/test_services_extended.py -q
run D2.2 "$P" -m pytest tests/test_persistence.py -q
run D2.3 "$P" -m pytest tests/test_api_server.py -q
run D2.4 "$P" -m pytest tests/test_cli.py -q
run D2.5 "$P" -m pytest tests/test_island.py -q
run D2.6 "$P" -m pytest tests/test_resolver.py -q
# M3
run D3.1 "$P" -m pytest tests/test_gui_smoke.py -q
run D3.2 "$P" -m pytest tests/test_dpi.py -q
run D3.3 "$P" -m pytest tests/test_tray.py -q
run D3.4 "$P" -m pytest tests/test_logging.py -q
run D3.5 "$P" -m pytest tests/test_logging.py -q -k rotate
run D3.6 "$P" -m pytest tests/test_config.py -q -k corrupt
run D3.7 "$P" -m pytest tests/test_singleton.py -q
# M4
run D4.1 grep -q "desop/__main__.py" desop.spec
run D4.2 sh -c 'test $(ls -d release/desop-* 2>/dev/null | wc -l) -le 1'
run D4.3 "$P" tools/release.py --target win-x64 --check
run D4.4 "$P" tools/release.py --repro-check
run D4.5 grep -qE "desop(\.exe)? status" scripts/acceptance.ps1
run D4.6 test -s .github/workflows/ci.yml
# M5
run D5.1 test -s docs/SUPPORT.md
run D5.2 test -s docs/KNOWN-ISSUES.md
run D5.3 sh -c "head -5 CHANGELOG.md | grep -q '## \[$V\]'"
run D5.4 grep -qi "startup" scripts/uninstall.ps1
# M6
run D6.1 grep -q "S0" docs/SUPPORT.md
run D6.2 "$P" -m pytest tests/test_doctor_bundle.py -q
run D6.3 "$P" -m pytest tests/test_updater.py -q
run D6.4 "$P" -m pytest tests/test_migrate.py -q
run D6.5 test -s docs/DEPRECATIONS.md
echo "-----"
echo "TOTAL PASS=$PASS FAIL=$FAIL"
[ "$FAIL" -eq 0 ]
