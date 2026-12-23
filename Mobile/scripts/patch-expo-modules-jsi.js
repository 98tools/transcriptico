#!/usr/bin/env node
/**
 * expo-modules-jsi 58.0.24 still captures a task-isolated `slot` pointer inside
 * a JavaScriptActor closure. Xcode 26.2 and newer reject that with:
 *   sending 'slot' risks causing data races
 * Wrap the pointer in UncheckedSendable, which this package already uses for
 * the same capture pattern.
 */
const fs = require("fs");
const path = require("path");

const target = path.join(
  __dirname,
  "..",
  "node_modules",
  "expo-modules-jsi",
  "apple",
  "Sources",
  "ExpoModulesJSI",
  "Runtime",
  "Values",
  "JavaScriptObject.swift",
);

if (!fs.existsSync(target)) {
  console.log("expo-modules-jsi is not installed; skip the Xcode 26 JSI patch");
  process.exit(0);
}

const original = fs.readFileSync(target, "utf8");
const patchedMarker = "let slotPointer = UncheckedSendable(slot)";
if (original.includes(patchedMarker)) {
  console.log("expo-modules-jsi already has the Xcode 26 JSI patch");
  process.exit(0);
}

const before = `    // The isolated closure below runs synchronously on this thread.
    nonisolated(unsafe) let slot = buffer.baseAddress!
    expo.emplaceUndefined(slot)
    defer {
      expo.destroyValues(slot, 1)
    }
    // The runtime can't be deallocated during a call on its JavaScript thread, so it's borrowed without
    // a retain.
    try runtime._withUnsafeGuaranteedRef { runtime in
      try JavaScriptActor.assumeIsolated {
        try encode(JavaScriptValue.Slot(slot), runtime)
      }
    }`;

const after = `    let slot = buffer.baseAddress!
    // The isolated closure below runs synchronously on this thread.
    // Wrap the pointer so Swift 6.2 does not treat it as a task-isolated capture.
    let slotPointer = UncheckedSendable(slot)
    expo.emplaceUndefined(slot)
    defer {
      expo.destroyValues(slot, 1)
    }
    // The runtime can't be deallocated during a call on its JavaScript thread, so it's borrowed without
    // a retain.
    try runtime._withUnsafeGuaranteedRef { runtime in
      try JavaScriptActor.assumeIsolated {
        try encode(JavaScriptValue.Slot(slotPointer.value), runtime)
      }
    }`;

if (!original.includes(before)) {
  console.error(
    "expo-modules-jsi JavaScriptObject.swift no longer matches the Xcode 26 patch site. Update scripts/patch-expo-modules-jsi.js.",
  );
  process.exit(1);
}

fs.writeFileSync(target, original.replace(before, after));
console.log("Patched expo-modules-jsi for Xcode 26.2 and newer");
