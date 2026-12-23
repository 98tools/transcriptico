const fs = require("fs");
const os = require("os");
const path = require("path");
const {
  withDangerousMod,
  withFinalizedMod,
  withGradleProperties,
  withInfoPlist,
  withEntitlementsPlist,
  AndroidConfig,
} = require("expo/config-plugins");

function androidSdkDir() {
  const candidates = [
    process.env.ANDROID_HOME,
    process.env.ANDROID_SDK_ROOT,
    path.join(os.homedir(), ".local/opt/android-sdk"),
    path.join(os.homedir(), "Android/Sdk"),
  ];
  return candidates.find((dir) => dir && fs.existsSync(dir));
}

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
  config = withDangerousMod(config, [
    "android",
    async (mod) => {
      const sdk = androidSdkDir();
      if (sdk) {
        fs.writeFileSync(path.join(mod.modRequest.platformProjectRoot, "local.properties"), `sdk.dir=${sdk}\n`);
      }
      return mod;
    },
  ]);
  config = withFinalizedMod(config, [
    "ios",
    async (mod) => {
      const pbxproj = path.join(
        mod.modRequest.platformProjectRoot,
        "transcriptico.xcodeproj",
        "project.pbxproj",
      );
      if (fs.existsSync(pbxproj)) {
        const original = fs.readFileSync(pbxproj, "utf8");
        const next = original.replace(/^[ \t]*DevelopmentTeam = undefined;\n/gm, "");
        if (next !== original) {
          fs.writeFileSync(pbxproj, next);
        }
      }
      return mod;
    },
  ]);
  return config;
}

module.exports = withTranscriptico;
