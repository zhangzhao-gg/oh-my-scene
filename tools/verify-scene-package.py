#!/usr/bin/env python3
"""Read-only validation of declared scene-package files and MOD compatibility.

[INPUT]: schema-1 manifest, package files, optional isolated baseline MOD
[OUTPUT]: JSON evidence, exact install-path checks and exit code 0 PASS, 1 FAIL, or 2 INCOMPLETE
[POS]: delivery check; does not install, parse BRF/DDS, or replace engine testing
[PROTOCOL]: Changes require checking tools/AGENTS.md and tests/AGENTS.md.
"""

import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import re
import stat
import sys


class Invalid(ValueError):
    pass


def require(condition, message):
    if not condition:
        raise Invalid(message)


def fields(value, required, optional=()):
    require(isinstance(value, dict), "expected object")
    require(set(value) == set(required) | (set(value) & set(optional)),
            "missing or unknown fields")
    return value


def array(value, name):
    require(isinstance(value, list) and len(value) <= 4096, name + " must be a bounded array")
    return value


def digest(value):
    require(isinstance(value, str) and re.fullmatch(r"[0-9a-f]{64}", value),
            "sha256 must be 64 lowercase hex digits")
    return value


def relative(value):
    require(isinstance(value, str) and value and len(value) <= 1024, "invalid relative path")
    require(not any(ord(c) < 32 for c in value) and not any(c in value for c in '\"<>|?*:\\'),
            "path contains drive, control character, or backslash")
    parts = value.split("/")
    require(all(p and p not in (".", "..") and p.rstrip(" .") == p for p in parts),
            "path must be canonical and cannot traverse directories")
    reserved = {"con", "prn", "aux", "nul", "conin$", "conout$"}
    require(all(p.split(".", 1)[0].casefold() not in reserved
                and not re.fullmatch(r"(?:com|lpt)[1-9]", p.split(".", 1)[0], re.IGNORECASE)
                for p in parts), "Windows device paths are not accepted")
    return value


def no_links(path, directory=False):
    for item in [*reversed(path.parents), path]:
        require(not item.is_symlink(), "symbolic links are not accepted: " + str(item))
    mode = path.stat().st_mode
    require(stat.S_ISDIR(mode) if directory else stat.S_ISREG(mode),
            "expected directory" if directory else "expected regular file")
    return path


def root(value):
    return no_links(Path(os.path.abspath(value)), directory=True)


def file_at(directory, value):
    return no_links(directory / relative(value))


def sha(path):
    h = hashlib.sha256()
    with path.open("rb") as f:
        for block in iter(lambda: f.read(262144), b""):
            h.update(block)
    return h.hexdigest()


def text(path, limit=16 * 1024 * 1024):
    require(path.stat().st_size <= limit, "text file exceeds size limit")
    return path.read_text(encoding="utf-8-sig").replace("\r\n", "\n").replace("\r", "\n")


def props(path):
    lines = text(path).splitlines()
    require(len(lines) >= 2 and lines[0].strip() == "scene_propsfile version 1",
            "invalid scene_props header")
    require(re.fullmatch(r"[0-9]+", lines[1].strip()), "invalid scene_props count")
    count = int(lines[1].strip())
    blocks = []
    names = set()
    for line in lines[2:]:
        line = line.rstrip()
        if line.lstrip().startswith("spr_"):
            words = line.split()
            require(len(words) >= 5 and words[0] not in names,
                    "invalid or duplicate scene_props record")
            names.add(words[0])
            blocks.append([line])
        elif line.strip():
            require(blocks, "unexpected text before scene_props records")
            blocks[-1].append(line)
    require(count == len(blocks), "scene_props count differs from actual records")
    return blocks


def scene_record(path, scene):
    lines = [line.strip() for line in text(path, 131072).splitlines()]
    require(len(lines) == 4 and all(lines), "scene record must contain exactly four nonempty lines")
    words = lines[0].split()
    require(len(words) == 11 and words[0] == scene["id"], "invalid scene header or scene id")
    flags = words[2].lstrip("0") or "0"
    require(re.fullmatch(r"[0-9]+", words[2]) and len(flags) <= 10 and int(flags) <= 0xFFFFFFFF,
            "invalid scene flags")
    values = [float(x) for x in words[5:10]]
    require(all(math.isfinite(x) for x in values), "nonfinite scene dimensions or water level")
    require(values[0] <= values[2] and values[1] <= values[3], "invalid scene bounds")
    require(words[10].lower() == scene["terrain_code"].lower(), "terrain code differs from scene record")
    for line in lines[1:3]:
        row = line.split()
        require(row[0].isdigit() and int(row[0]) == len(row) - 1, "invalid scene list count")
    require(re.fullmatch(r"[A-Za-z0-9_]+", lines[3]), "invalid outer terrain mesh")


def manifest_file(package, value):
    path = Path(value)
    if path.is_absolute():
        try:
            value = path.relative_to(package).as_posix()
        except ValueError as e:
            raise Invalid("manifest must be inside the package") from e
    return file_at(package, value)


def unique_json(pairs):
    result = {}
    for k, v in pairs:
        require(k not in result, "duplicate JSON key: " + k)
        result[k] = v
    return result


def verify(package_name, manifest_name, module_name=None):
    package = root(package_name)
    module = root(module_name) if module_name else None
    manifest = json.loads(text(manifest_file(package, manifest_name), 1024 * 1024),
                          object_pairs_hook=unique_json)
    fields(manifest, ("schema_version", "files", "dependencies", "scene", "props", "module_ini"))
    require(type(manifest["schema_version"]) is int and manifest["schema_version"] == 1,
            "unsupported schema_version")
    sources, targets, required_targets = set(), {}, set()

    def file_target(target):
        key = target.casefold()
        parts = key.split("/")
        require(not any("/".join(parts[:i]) in required_targets for i in range(1, len(parts)))
                and not any(other.startswith(key + "/") for other in required_targets),
                "file target is an ancestor of another required file: " + target)
        required_targets.add(key)

    def checked_file(item, installed=False):
        fields(item, ("path", "target", "sha256") if installed else ("path", "sha256"))
        source = relative(item["path"])
        require(source.casefold() not in sources, "duplicate package path")
        sources.add(source.casefold())
        path = file_at(package, source)
        require(sha(path) == digest(item["sha256"]), "file sha256 mismatch: " + source)
        return path

    for item in array(manifest["files"], "files"):
        path = checked_file(item, installed=True)
        target = relative(item["target"])
        require(target.casefold() not in targets, "duplicate MOD target")
        file_target(target)
        targets[target.casefold()] = (target, path, item["sha256"])
    require(targets, "package has no files")
    scene = fields(manifest["scene"], ("id", "sco", "record", "terrain_code"))
    require(isinstance(scene["id"], str) and re.fullmatch(r"scn_[A-Za-z0-9_]+", scene["id"]),
            "invalid scene id")
    require(relative(scene["sco"]) == "SceneObj/" + scene["id"] + ".sco", "SCO target differs from scene id")
    require(scene["sco"].casefold() in targets, "scene SCO is not packaged")
    require(targets[scene["sco"].casefold()][0] == scene["sco"], "scene SCO target spelling differs")
    require(isinstance(scene["terrain_code"], str) and re.fullmatch(r"0x[0-9a-fA-F]+", scene["terrain_code"]),
            "invalid terrain code")
    scene_record(checked_file(scene["record"]), scene)
    ini = text(checked_file(manifest["module_ini"]), 131072)
    dependencies = {}
    incomplete = []
    for dep in array(manifest["dependencies"], "dependencies"):
        fields(dep, ("source", "target"), ("sha256",))
        require(dep["source"] in ("package", "module"), "unknown dependency source")
        target = relative(dep["target"])
        key = target.casefold()
        require(key not in dependencies, "duplicate dependency target")
        dependencies[key] = dep
        expected = digest(dep["sha256"]) if "sha256" in dep else None
        if dep["source"] == "package":
            require(key in targets, "declared package dependency is missing: " + target)
            require(targets[key][0] == target, "dependency target spelling differs: " + target)
            if expected:
                require(expected == targets[key][2], "dependency hash differs from file hash")
        else:
            require(key not in targets, "external dependency conflicts with packaged target")
            file_target(target)
            if module is None:
                incomplete.append("external dependency requires --module: " + target)
            else:
                path = file_at(module, target)
                require(expected is None or sha(path) == expected, "external dependency hash mismatch")
    loaded = set()
    for line in ini.splitlines():
        line = line.split("#", 1)[0].strip()
        if not line:
            continue
        words = line.split("=")
        require(len(words) == 2 and words[0].strip() in ("load_mod_resource", "load_module_resource"),
                "append file only accepts module resource loading directives")
        resource = words[1].strip()
        require(re.fullmatch(r"[A-Za-z0-9_-]+", resource), "invalid module resource name")
        target = "Resource/" + resource + ".brf"
        key = target.casefold()
        require(key not in loaded and key in dependencies, "duplicate or undeclared loaded BRF dependency")
        require(dependencies[key]["target"] == target, "loaded BRF target spelling differs: " + target)
        loaded.add(key)
    for key in targets:
        if key.endswith((".brf", ".dds")):
            require(key in dependencies and dependencies[key]["source"] == "package",
                    "packaged resource must be declared as dependency")
        if key.startswith("resource/") and key.endswith(".brf"):
            require(key in loaded, "packaged BRF has no append loading directive")
    prop_spec = fields(manifest["props"], ("target", "baselines"))
    require(prop_spec["target"] == "scene_props.txt" and "scene_props.txt" in targets,
            "complete scene_props.txt must be packaged")
    require(targets["scene_props.txt"][0] == prop_spec["target"], "scene_props target spelling differs")
    new_path = targets["scene_props.txt"][1]
    new_props = props(new_path)
    baselines = {}
    for baseline in array(prop_spec["baselines"], "baselines"):
        fields(baseline, ("sha256", "count"))
        key = digest(baseline["sha256"])
        count = baseline["count"]
        require(type(count) is int and 0 <= count <= len(new_props), "invalid baseline prop count")
        require(key not in baselines, "duplicate baseline hash")
        baselines[key] = count
    require(baselines, "at least one compatible original baseline is required")
    if module is None:
        incomplete.append("scene_props compatibility requires --module")
    else:
        old_path = file_at(module, "scene_props.txt")
        old_hash = sha(old_path)
        old_props = props(old_path)
        if old_hash != targets["scene_props.txt"][2]:
            require(old_hash in baselines and len(old_props) == baselines[old_hash],
                    "incompatible scene_props baseline")
        require(new_props[:len(old_props)] == old_props, "scene_props original record order or script block changed")
    return {"status": "INCOMPLETE" if incomplete else "PASS",
            "schema_version": 1, "scene": scene["id"], "files": len(targets),
            "dependencies": len(dependencies), "scene_props_count": len(new_props),
            "scope": "declared_files_dependencies_scene_record_and_props_prefix",
            "incomplete": incomplete,
            "limitations": ["BRF/DDS internal references and SCO object indices are not parsed",
                              "Engine loading, movement, scripts and multiplayer require separate tests"]}


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("package_dir")
    parser.add_argument("--manifest", required=True)
    parser.add_argument("--module")
    args = parser.parse_args()
    try:
        result = verify(args.package_dir, args.manifest, args.module)
    except (Invalid, OSError, ValueError, TypeError, KeyError, OverflowError, RecursionError) as e:
        result = {"status": "FAIL", "error": str(e)}
    print(json.dumps(result, ensure_ascii=False))
    return {"PASS": 0, "FAIL": 1, "INCOMPLETE": 2}[result["status"]]


if __name__ == "__main__":
    sys.exit(main())
