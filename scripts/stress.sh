#!/usr/bin/env bash
set -euo pipefail

# Resolve rush binary
ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
RUSH_BIN_DEFAULTS=(
  "$ROOT_DIR/target/release/rush"
  "$ROOT_DIR/target/debug/rush"
  "rush"
)

RUSH_BIN="${RUSH_BIN:-}"
if [[ -z "${RUSH_BIN}" ]]; then
  for cand in "${RUSH_BIN_DEFAULTS[@]}"; do
    if command -v "$cand" >/dev/null 2>&1 || [[ -x "$cand" ]]; then
      RUSH_BIN="$cand"
      break
    fi
  done
fi

if [[ -z "${RUSH_BIN:-}" ]]; then
  echo "Error: rush binary not found. Build it first: cargo build --release" >&2
  exit 1
fi

echo "Using rush binary: $RUSH_BIN"

tmpdir="$(mktemp -d)"
cleanup() { rm -rf "$tmpdir"; }
trap cleanup EXIT

time_it() {
  local label="$1"; shift
  local start end dur
  start=$(python3 - <<'PY'
import time; print(time.time())
PY
)
  # shellcheck disable=SC2068
  "$@"
  end=$(python3 - <<'PY'
import time; print(time.time())
PY
)
  dur=$(python3 - <<PY
s=$start; e=$end
print(f"{e - s:.3f}")
PY
)
  printf "[time] %-30s %7.3fs\n" "$label" "$dur"
}

pass_count=0
fail_count=0

run_case() {
  local name="$1"; shift
  if "$@"; then
    echo "[ok]   $name"
    ((pass_count++)) || true
  else
    echo "[fail] $name" >&2
    ((fail_count++)) || true
  fi
}

# 1) Large output pipeline
run_case "large pipeline (yes|head|wc)" bash -lc "
  out=\$(printf 'yes x | head -n 200000 | wc -l\n' | \"${RUSH_BIN}\")
  out_no_ws=\$(echo \"\${out}\" | tr -d '[:space:]')
  [[ \"\${out_no_ws}\" == \"200000\" ]]
"
time_it "large pipeline (200k lines)" bash -lc "
  printf 'yes x | head -n 200000 | wc -l\n' | \"${RUSH_BIN}\" >/dev/null
"

# 2) Text transform pipeline
run_case "text transform pipeline" bash -lc "
  out=\$(printf 'seq 1 50000 | grep 9 | wc -l\n' | \"${RUSH_BIN}\")
  # Rough sanity: count should be > 4000
  [[ \${out:-0} -gt 4000 ]]
"
time_it "text transform (50k seq)" bash -lc "
  printf 'seq 1 50000 | grep 9 | wc -l\n' | \"${RUSH_BIN}\" >/dev/null
"

# 3) Redirection with big file
run_case "redirection (cat < big > out)" bash -lc "
  dd if=/dev/zero of='${tmpdir}/big.bin' bs=1m count=10 status=none
  printf 'cat < %s > %s\n' '${tmpdir}/big.bin' '${tmpdir}/out.bin' | \"${RUSH_BIN}\" >/dev/null
  [[ -f '${tmpdir}/out.bin' ]] && [[ \$(stat -f %z '${tmpdir}/out.bin') -eq 10485760 ]]
"
time_it "redir 10MB cat" bash -lc "
  printf 'cat < %s > %s\n' '${tmpdir}/big.bin' '${tmpdir}/out2.bin' | \"${RUSH_BIN}\" >/dev/null
"

# 4) Background jobs burst
run_case "background burst (sleep & x50)" bash -lc "
  { for i in \$(seq 1 50); do echo 'sleep 0.2 &'; done; echo echo done; } | \"${RUSH_BIN}\" | tail -n1 | grep -q 'done'
"
time_it "bg burst (50 sleeps)" bash -lc "
  { for i in \$(seq 1 50); do echo 'sleep 0.2 &'; done; echo echo done; } | \"${RUSH_BIN}\" >/dev/null
"

echo
echo "Passed: $pass_count  Failed: $fail_count"
[[ $fail_count -eq 0 ]]
