"""Python adapter for RAGC's portable snapshot CLI."""

import json
from pathlib import Path
import subprocess


class Snapshot:
    def __init__(self, artifact, *, binary="ragc", timeout=10):
        self.artifact = Path(artifact).resolve()
        self.binary = binary
        self.timeout = timeout

    def dependency_owners(self, service, *, as_of, groups=()):
        """Query one snapshot. The host must supply groups from verified identity."""
        args = [
            str(self.binary), "snapshot", "dependency-owners",
            "--artifact", str(self.artifact), "--as-of", str(as_of),
        ]
        for group in groups:
            args.extend(("--group", group))
        args.extend(("--", service))
        result = subprocess.run(
            args, check=True, capture_output=True, encoding="utf-8", timeout=self.timeout,
        )
        return json.loads(result.stdout)
