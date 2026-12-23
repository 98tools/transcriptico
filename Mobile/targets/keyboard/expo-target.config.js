/** @type {import('@bacons/apple-targets/app.plugin').Config} */
module.exports = {
  type: "keyboard",
  name: "transcripticoKeyboard",
  displayName: "transcriptico",
  bundleIdentifier: ".keyboard",
  deploymentTarget: "16.4",
  frameworks: ["UIKit"],
  entitlements: {
    "com.apple.security.application-groups": ["group.tools98.transcriptico"],
  },
};
