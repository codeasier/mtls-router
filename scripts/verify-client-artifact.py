#!/usr/bin/env python3
"""Reject packaged native credentials; do not print their contents."""
import re
import sys
from pathlib import Path


def verify(root):
    if not root.exists():
        raise ValueError("client artifact is missing")
    paths = root.rglob("*") if root.is_dir() else [root]
    for path in paths:
        name = path.name.lower()
        if name.endswith((".key", ".p12", ".pfx")) or name in {"client-auth-ca.pem", "upstream-ca.pem", "client-key.pem", "client-cert.pem"}:
            raise ValueError("client artifact contains retired certificate material")
        if name == "secrets" or name == "state.json" and path.parent.name.lower() in {"auth", "identity"}:
            raise ValueError("client artifact contains private runtime state")
        if path.is_symlink() or not path.is_file():
            continue
        data = path.read_bytes()
        if re.search(rb"-----BEGIN (?:[A-Z0-9]+ )*PRIVATE KEY-----\s+[A-Za-z0-9+/=]{32,}", data):
            raise ValueError("client artifact contains a private key")
        if re.search(rb'"(?:access_token|refresh_token|verifier)"\s*:\s*"[A-Za-z0-9_-]{43}"', data):
            raise ValueError("client artifact contains a private session proof")


if __name__ == "__main__":
    try:
        if len(sys.argv) != 2:
            raise ValueError("expected one client artifact path")
        verify(Path(sys.argv[1]))
    except (OSError, ValueError) as error:
        # OSError paths can themselves contain sensitive user data.
        sys.exit(str(error) if isinstance(error, ValueError) else "client artifact could not be read")
