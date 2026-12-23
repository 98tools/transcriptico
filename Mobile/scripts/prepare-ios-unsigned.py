#!/usr/bin/env python3
"""Prepare the generated iOS project for an unsigned CI device build."""

from __future__ import annotations

import hashlib
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PBXPROJ = ROOT / "ios" / "transcriptico.xcodeproj" / "project.pbxproj"


def object_id(name: str) -> str:
    return hashlib.md5(name.encode("utf-8")).hexdigest()[:24].upper()


def ensure_keyboard_frameworks(text: str) -> str:
    if "transcripticoKeyboard" not in text:
        raise SystemExit("generated project is missing the transcripticoKeyboard target")

    keyboard_target = re.search(
        r"(/\* Begin PBXNativeTarget section \*/.*?/\* transcripticoKeyboard \*/ = \{.*?\n\t\t\};)",
        text,
        re.S,
    )
    if not keyboard_target:
        raise SystemExit("could not find the transcripticoKeyboard native target")

    target_block = keyboard_target.group(1)
    if "PBXFrameworksBuildPhase" in target_block or "/* Frameworks */" in target_block:
        return text

    frameworks_id = object_id("transcripticoKeyboard.frameworks")
    file_ref_id = object_id("transcripticoKeyboard.UIKit.file")
    build_file_id = object_id("transcripticoKeyboard.UIKit.build")

    if "/* Begin PBXFrameworksBuildPhase section */" not in text:
        raise SystemExit("generated project is missing a Frameworks build phase section")

    text = text.replace(
        "/* Begin PBXFrameworksBuildPhase section */\n",
        "/* Begin PBXFrameworksBuildPhase section */\n"
        f"\t\t{frameworks_id} /* Frameworks */ = {{\n"
        "\t\t\tisa = PBXFrameworksBuildPhase;\n"
        "\t\t\tbuildActionMask = 2147483647;\n"
        "\t\t\tfiles = (\n"
        f"\t\t\t\t{build_file_id} /* UIKit.framework in Frameworks */,\n"
        "\t\t\t);\n"
        "\t\t\trunOnlyForDeploymentPostprocessing = 0;\n"
        "\t\t};\n",
        1,
    )
    text = text.replace(
        "/* Begin PBXBuildFile section */\n",
        "/* Begin PBXBuildFile section */\n"
        f"\t\t{build_file_id} /* UIKit.framework in Frameworks */ = {{isa = PBXBuildFile; fileRef = {file_ref_id} /* UIKit.framework */; }};\n",
        1,
    )
    text = text.replace(
        "/* Begin PBXFileReference section */\n",
        "/* Begin PBXFileReference section */\n"
        f"\t\t{file_ref_id} /* UIKit.framework */ = {{isa = PBXFileReference; lastKnownFileType = wrapper.framework; name = UIKit.framework; path = System/Library/Frameworks/UIKit.framework; sourceTree = SDKROOT; }};\n",
        1,
    )

    def insert_phase(match: re.Match[str]) -> str:
        block = match.group(0)
        if frameworks_id in block:
            return block
        return block.replace(
            "buildPhases = (\n",
            "buildPhases = (\n"
            f"\t\t\t\t{frameworks_id} /* Frameworks */,\n",
            1,
        )

    updated, count = re.subn(
        r"\t\t[A-Z0-9]+ /\* transcripticoKeyboard \*/ = \{\n\t\t\tisa = PBXNativeTarget;\n\t\t\tbuildPhases = \(.*?\n\t\t\t\);",
        insert_phase,
        text,
        count=1,
        flags=re.S,
    )
    if count != 1:
        raise SystemExit("could not add a Frameworks phase to transcripticoKeyboard")
    return updated


def main() -> None:
    if not PBXPROJ.is_file():
        raise SystemExit(f"missing {PBXPROJ}")

    text = PBXPROJ.read_text()
    text = text.replace("DevelopmentTeam = undefined;\n", "")
    text = text.replace("ProvisioningStyle = Automatic;", "ProvisioningStyle = Manual;")
    text = text.replace("CODE_SIGN_STYLE = Automatic;", "CODE_SIGN_STYLE = Manual;")
    text = text.replace("REGISTER_APP_GROUPS = YES;", "REGISTER_APP_GROUPS = NO;")
    text = re.sub(r"^[ \t]*CODE_SIGN_ENTITLEMENTS = .*;\n", "", text, flags=re.M)
    text = ensure_keyboard_frameworks(text)
    PBXPROJ.write_text(text)
    print(f"Prepared unsigned iOS project at {PBXPROJ}")


if __name__ == "__main__":
    main()
