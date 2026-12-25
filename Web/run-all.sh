#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
LOG_DIR="$ROOT_DIR/.logs"
mkdir -p "$LOG_DIR"

free_port() {
  local port="$1"
  local pids
  if command -v lsof >/dev/null 2>&1; then
    pids="$(lsof -ti ":$port" || true)"
  elif command -v fuser >/dev/null 2>&1; then
    pids="$(fuser "$port/tcp" 2>/dev/null || true)"
  else
    echo "[transcriptico] lsof/fuser not found; skipping cleanup for port $port"
    return 0
  fi

  if [[ -n "${pids:-}" ]]; then
    echo "[transcriptico] stopping existing processes on port $port: $pids"
    # shellcheck disable=SC2086
    kill $pids 2>/dev/null || true
  fi
}

launch_app() {
  local name="$1"
  local dir="$2"
  local cmd="$3"
  local port="$4"
  local log_file="$LOG_DIR/$name.log"

  free_port "$port"
  echo "[transcriptico] starting $name on port $port"
  (
    cd "$ROOT_DIR/$dir"
    nohup bash -lc "$cmd" >"$log_file" 2>&1 &
    echo $! >"$LOG_DIR/$name.pid"
  )
  local pid
  pid="$(cat "$LOG_DIR/$name.pid")"
  if kill -0 "$pid" 2>/dev/null; then
    echo "[transcriptico] $name started with pid $pid"
    echo "[transcriptico] logs: $log_file"
  else
    echo "[transcriptico] $name failed to start; see $log_file"
  fi
}

launch_app "transcriptico-frontend" "frontend" "npm run build:watch" 9851
launch_app "transcriptico-backend" "backend" "npm run dev:local" 9852

echo "[transcriptico] all apps launched in background"
echo "[transcriptico] log directory: $LOG_DIR"
