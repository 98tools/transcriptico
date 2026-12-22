const {
  withGradleProperties,
  withInfoPlist,
  withEntitlementsPlist,
  AndroidConfig,
} = require("expo/config-plugins");

function setGradleProperty(properties, key, value) {
  const existing = properties.find((item) => item.type === "property" && item.key === key);
  if (existing) {
    existing.value = value;
    return;
  }
  properties.push({ type: "property", key, value });
}

function withTranscriptico(config) {
  config = withInfoPlist(config, (mod) => {
    mod.modResults.NSMicrophoneUsageDescription =
      "transcriptico listens on this device and writes the recognized text into the text box you are editing.";
    mod.modResults.UIBackgroundModes = Array.from(
      new Set([...(mod.modResults.UIBackgroundModes || []), "audio"]),
    );
    return mod;
  });
  config = withEntitlementsPlist(config, (mod) => {
    mod.modResults["com.apple.security.application-groups"] = ["group.tools98.transcriptico"];
    return mod;
  });
  config = AndroidConfig.Permissions.withPermissions(config, [
    "android.permission.RECORD_AUDIO",
    "android.permission.SYSTEM_ALERT_WINDOW",
    "android.permission.FOREGROUND_SERVICE",
    "android.permission.FOREGROUND_SERVICE_SPECIAL_USE",
    "android.permission.POST_NOTIFICATIONS",
    "android.permission.RECEIVE_BOOT_COMPLETED",
  ]);
  config = withGradleProperties(config, (mod) => {
    setGradleProperty(mod.modResults, "reactNativeArchitectures", "arm64-v8a,x86_64");
    return mod;
  });
  return config;
}

module.exports = withTranscriptico;
