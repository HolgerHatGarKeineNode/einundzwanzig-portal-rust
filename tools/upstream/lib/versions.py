"""Version numbers: SemVer ordering and the pins this repository records.

The pins come from Cargo.toml (the requirement), Cargo.lock (what is built), package.json and
package-lock.json. A missing or unreadable pin is an error, never a silent "up to date".
"""

from __future__ import annotations

import json
import os
import re
import tomllib
from dataclasses import dataclass, field

CRATE = "laravel-rust"
NPM_PACKAGE = "@fluxui-dev/react"

_SEMVER = re.compile(r"^(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?(?:\+[0-9A-Za-z.-]+)?$")


class VersionError(Exception):
    pass


def parse(version: str) -> tuple:
    """A sort key for a SemVer string; pre-releases sort before their release (SemVer 2.0 §11)."""
    match = _SEMVER.match(version.strip())
    if not match:
        raise VersionError(f"not a SemVer version: {version!r}")
    major, minor, patch, pre = match.groups()
    if pre is None:
        pre_key: tuple = (1,)
    else:
        parts = []
        for ident in pre.split("."):
            parts.append((0, int(ident), "") if ident.isdigit() else (1, 0, ident))
        pre_key = (0, tuple(parts))
    return (int(major), int(minor), int(patch), pre_key)


def is_prerelease(version: str) -> bool:
    return parse(version)[3] != (1,)


def is_newer(candidate: str, current: str) -> bool:
    return parse(candidate) > parse(current)


def strip_requirement(requirement: str) -> str:
    """`=0.1.3`, `^0.1.3` or `~0.1.3` to `0.1.3`; ranges are refused."""
    text = requirement.strip()
    text = re.sub(r"^(=|\^|~)\s*", "", text)
    parse(text)
    return text


@dataclass
class Pins:
    crate_requirement: str
    crate_version: str
    crate_exact: bool
    lock_crates: dict[str, str] = field(default_factory=dict)
    npm_requirement: str = ""
    npm_version: str = ""
    notes: list[str] = field(default_factory=list)


def _load(path: str) -> dict:
    """A TOML or JSON file by its extension; any failure is a VersionError."""
    try:
        with open(path, "rb") as fh:
            return tomllib.load(fh) if path.endswith((".toml", ".lock")) else json.load(fh)
    except (OSError, ValueError) as exc:  # TOMLDecodeError and JSONDecodeError are ValueErrors
        raise VersionError(f"cannot read {path}: {exc}") from exc


def read_pins(root: str) -> Pins:
    cargo_toml = os.path.join(root, "Cargo.toml")
    manifest = _load(cargo_toml)
    dep = manifest.get("dependencies", {}).get(CRATE)
    if dep is None:
        raise VersionError(f"{cargo_toml} has no `{CRATE}` dependency")
    requirement = dep if isinstance(dep, str) else dep.get("version", "")
    if not requirement:
        raise VersionError(f"{cargo_toml}: `{CRATE}` has no version requirement")
    pins = Pins(
        crate_requirement=requirement,
        crate_version=strip_requirement(requirement),
        crate_exact=requirement.strip().startswith("="),
    )
    if not pins.crate_exact:
        pins.notes.append(f"Cargo.toml requires `{CRATE} = \"{requirement}\"`, not an exact `=` pin.")

    cargo_lock = os.path.join(root, "Cargo.lock")
    lock = _load(cargo_lock)
    for package in lock.get("package", []):
        name = package.get("name", "")
        if name == CRATE or name.startswith(CRATE + "-"):
            pins.lock_crates[name] = package.get("version", "")
    locked = pins.lock_crates.get(CRATE)
    if locked is None:
        raise VersionError(f"{cargo_lock} has no `{CRATE}` package")
    if locked != pins.crate_version:
        pins.notes.append(f"Cargo.lock builds {CRATE} {locked}, Cargo.toml requires {requirement}; the lock wins.")
        pins.crate_version = locked
    drift = sorted(n for n, v in pins.lock_crates.items() if v != locked)
    if drift:
        pins.notes.append("Sub-crates on another version than laravel-rust: "
                          + ", ".join(f"{n} {pins.lock_crates[n]}" for n in drift))

    package_json = os.path.join(root, "package.json")
    npm_manifest = _load(package_json)
    npm_req = (npm_manifest.get("dependencies", {}).get(NPM_PACKAGE)
               or npm_manifest.get("devDependencies", {}).get(NPM_PACKAGE))
    if not npm_req:
        raise VersionError(f"{package_json} has no `{NPM_PACKAGE}` dependency")
    pins.npm_requirement = npm_req
    pins.npm_version = strip_requirement(npm_req)
    package_lock = os.path.join(root, "package-lock.json")
    if os.path.exists(package_lock):
        installed = _load(package_lock).get("packages", {}).get(f"node_modules/{NPM_PACKAGE}", {}).get("version")
        if installed and installed != pins.npm_version:
            pins.notes.append(f"package-lock.json installs {NPM_PACKAGE} {installed}, package.json asks {npm_req}; the lock wins.")
            pins.npm_version = installed
    return pins
