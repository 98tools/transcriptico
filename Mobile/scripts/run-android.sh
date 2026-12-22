#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=android-env.sh
source "$root/scripts/android-env.sh"

if [ -z "${JAVA_HOME:-}" ] || [ ! -x "$JAVA_HOME/bin/java" ]; then
  echo "JDK 17 is required. Set JAVA_HOME to the Java install directory." >&2
  exit 1
fi
if [ -z "${ANDROID_HOME:-}" ] || [ ! -d "$ANDROID_HOME" ]; then
  echo "Android SDK not found. Set ANDROID_HOME to the SDK directory." >&2
  exit 1
fi

mkdir -p "$root/android"
printf 'sdk.dir=%s\n' "$ANDROID_HOME" > "$root/android/local.properties"

# This JDK gets HTTP 404 from dl.google.com, while curl and Python succeed.
if ! python3 -c 'import socket; s=socket.create_connection(("127.0.0.1", 8765), 0.2); s.close()' 2>/dev/null; then
  python3 "$root/scripts/maven-proxy.py" >/tmp/transcriptico-maven-proxy.log 2>&1 &
  for _ in 1 2 3 4 5 6 7 8 9 10; do
    python3 -c 'import socket; s=socket.create_connection(("127.0.0.1", 8765), 0.2); s.close()' && break
    sleep 0.2
  done
fi

gradle_home="$root/.gradle-home"
mkdir -p "$gradle_home/init.d"
cp "$root/scripts/gradle-mirrors.init.gradle" "$gradle_home/init.d/transcriptico-mirrors.gradle"
if [ -d "$HOME/.gradle/caches" ] && [ ! -e "$gradle_home/caches" ]; then
  ln -s "$HOME/.gradle/caches" "$gradle_home/caches"
fi
if [ -d "$HOME/.gradle/wrapper" ] && [ ! -e "$gradle_home/wrapper" ]; then
  ln -s "$HOME/.gradle/wrapper" "$gradle_home/wrapper"
fi
export GRADLE_USER_HOME="$gradle_home"

"$root/scripts/build-android-engine.sh"
cd "$root"
exec npx expo run:android "$@"
