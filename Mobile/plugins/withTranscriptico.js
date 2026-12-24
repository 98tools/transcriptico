const fs = require("fs");
const os = require("os");
const path = require("path");
const {
  withDangerousMod,
  withFinalizedMod,
  withGradleProperties,
  withInfoPlist,
  withEntitlementsPlist,
  withAndroidManifest,
  AndroidConfig,
} = require("expo/config-plugins");

const AUDIO_MIME_TYPES = [
  "audio/*",
  "application/ogg",
  "application/x-ogg",
  "audio/opus",
  "audio/ogg",
  "audio/mpeg",
  "audio/mp4",
  "audio/aac",
  "audio/flac",
  "audio/wav",
  "audio/x-wav",
  "audio/x-m4a",
  "audio/amr",
  "audio/3gpp",
  "audio/webm",
  "video/mp4",
  "video/3gpp",
  "video/webm",
];

function intentFilter(action, extras) {
  return {
    action: [{ $: { "android:name": action } }],
    category: [{ $: { "android:name": "android.intent.category.DEFAULT" } }],
    data: extras,
  };
}

function mimeData(mimeType, scheme) {
  const data = { "android:mimeType": mimeType };
  if (scheme) data["android:scheme"] = scheme;
  return { $: data };
}

function addAudioShareFilters(androidManifest) {
  const application = AndroidConfig.Manifest.getMainApplicationOrThrow(androidManifest);
  const activity = (application.activity || []).find((item) => item.$["android:name"] === ".MainActivity");
  if (!activity) return androidManifest;
  activity["intent-filter"] = activity["intent-filter"] || [];
  const already = activity["intent-filter"].some((filter) =>
    (filter.action || []).some((item) => item.$["android:name"] === "android.intent.action.SEND"),
  );
  if (already) return androidManifest;
  const sendData = AUDIO_MIME_TYPES.map((mime) => mimeData(mime));
  activity["intent-filter"].push(intentFilter("android.intent.action.SEND", sendData));
  activity["intent-filter"].push(intentFilter("android.intent.action.SEND_MULTIPLE", sendData));
  for (const scheme of ["content", "file"]) {
    activity["intent-filter"].push(
      intentFilter(
        "android.intent.action.VIEW",
        AUDIO_MIME_TYPES.map((mime) => mimeData(mime, scheme)),
      ),
    );
  }
  return androidManifest;
}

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
    mod.modResults.LSSupportsOpeningDocumentsInPlace = false;
    mod.modResults.CFBundleDocumentTypes = [
      {
        CFBundleTypeName: "Audio",
        CFBundleTypeRole: "Viewer",
        LSHandlerRank: "Alternate",
        LSItemContentTypes: [
          "public.audio",
          "public.mp3",
          "public.mpeg-4-audio",
          "com.apple.m4a-audio",
          "com.microsoft.waveform-audio",
          "public.aiff-audio",
          "public.aac-audio",
          "org.xiph.flac",
          "org.xiph.ogg",
          "public.ogg",
        ],
      },
    ];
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
  config = withAndroidManifest(config, (mod) => {
    mod.modResults = addAudioShareFilters(mod.modResults);
    return mod;
  });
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
