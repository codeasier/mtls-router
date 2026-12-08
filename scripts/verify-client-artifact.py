#!/usr/bin/env python3
"""Reject packaged native credentials; do not print their contents.

`--report-paths` is diagnostic-only: it prints the rejecting rule and the
entry path relative to the scanned root, never file contents, and still
exits non-zero. Default mode keeps the original closed error message.

Name-based rules apply to every entry. Content rules are skipped only for
bundled ELF shared objects (`*.so`, `*.so.N`): upstream runtime libraries
such as GnuTLS embed their own PEM test keys, which are not client
credentials. Client executables and every other file stay fully scanned.
"""
import re
import sys
from pathlib import Path

PRIVATE_KEY = re.compile(rb"-----BEGIN (?:[A-Z0-9]+ )*PRIVATE KEY-----\s+[A-Za-z0-9+/=]{32,}")
SESSION_PROOF = re.compile(rb'"(?:access_token|refresh_token|verifier)"\s*:\s*"[A-Za-z0-9_-]{43}"')
RETIRED_SUFFIXES = (".key", ".p12", ".pfx")
RETIRED_NAMES = {"client-auth-ca.pem", "upstream-ca.pem", "client-key.pem", "client-cert.pem"}
SHARED_OBJECT_NAME = re.compile(r"\.so(\.\d+)*$")
ELF_MAGIC = b"\x7fELF"
ELF_TYPE_OFFSET = 16
ELF_SHARED_OBJECT = 3


def is_shared_object(name, data):
    return (
        SHARED_OBJECT_NAME.search(name) is not None
        and data[:4] == ELF_MAGIC
        and len(data) >= ELF_TYPE_OFFSET + 2
        and int.from_bytes(data[ELF_TYPE_OFFSET : ELF_TYPE_OFFSET + 2], "little") == ELF_SHARED_OBJECT
    )


def violations(root):
    if not root.exists():
        raise ValueError("client artifact is missing")
    for path in root.rglob("*") if root.is_dir() else [root]:
        name = path.name.lower()
        relative = path.relative_to(root).as_posix() if root.is_dir() else path.name
        if name.endswith(RETIRED_SUFFIXES) or name in RETIRED_NAMES:
            yield "client artifact contains retired certificate material", relative
            continue
        if name == "secrets" or name == "state.json" and path.parent.name.lower() in {"auth", "identity"}:
            yield "client artifact contains private runtime state", relative
            continue
        if path.is_symlink() or not path.is_file():
            continue
        data = path.read_bytes()
        if is_shared_object(name, data):
            continue
        if PRIVATE_KEY.search(data):
            yield "client artifact contains a private key", relative
        if SESSION_PROOF.search(data):
            yield "client artifact contains a private session proof", relative


def verify(root):
    for message, _relative in violations(root):
        raise ValueError(message)


if __name__ == "__main__":
    try:
        arguments = sys.argv[1:]
        report = "--report-paths" in arguments
        targets = [value for value in arguments if value != "--report-paths"]
        if len(targets) != 1:
            raise ValueError("expected one client artifact path")
        found = list(violations(Path(targets[0])))
        if report:
            for message, relative in found:
                print(f"{message}: {relative}")
            sys.exit(1 if found else 0)
        if found:
            raise ValueError(found[0][0])
    except (OSError, ValueError) as error:
        # OSError paths can themselves contain sensitive user data.
        sys.exit(str(error) if isinstance(error, ValueError) else "client artifact could not be read")
