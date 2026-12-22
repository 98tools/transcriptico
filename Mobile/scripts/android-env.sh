#!/usr/bin/env bash
# Resolve the JDK and Android SDK used by the transcriptico Android build.

if [ -z "${JAVA_HOME:-}" ]; then
  if [ -x "$HOME/.local/opt/jdk-17/bin/java" ]; then
    export JAVA_HOME="$HOME/.local/opt/jdk-17"
  elif [ -x /usr/lib/jvm/java-17-openjdk-amd64/bin/java ]; then
    export JAVA_HOME="/usr/lib/jvm/java-17-openjdk-amd64"
  fi
fi

if [ -z "${ANDROID_HOME:-}" ]; then
  if [ -d "$HOME/.local/opt/android-sdk" ]; then
    export ANDROID_HOME="$HOME/.local/opt/android-sdk"
  elif [ -d "$HOME/Android/Sdk" ]; then
    export ANDROID_HOME="$HOME/Android/Sdk"
  fi
fi

export ANDROID_SDK_ROOT="${ANDROID_SDK_ROOT:-${ANDROID_HOME:-}}"
if [ -n "${JAVA_HOME:-}" ]; then
  export PATH="$JAVA_HOME/bin:$PATH"
fi
if [ -n "${ANDROID_HOME:-}" ]; then
  export PATH="$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:$PATH"
fi
