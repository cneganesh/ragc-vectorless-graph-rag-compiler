"""Download pinned Backstage descriptors and score manually labeled questions."""

import argparse
import json
import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from urllib.request import urlopen

BACKSTAGE = "3e7b88dd5439be33672b146831f49c8d5a98b3da"
DEMO = "d0e2fdbc659445546ff2718c3a51c478f7aef232"
EXAMPLES = "packages/catalog-model/examples/"
COMPONENTS = (
    "artist-lookup petstore playback-lib playback-order podcast-api queue-proxy "
    "searcher shuffle-api wayback-archive wayback-archive-ingestion "
    "wayback-archive-storage wayback-search www-artist"
).split()
ARCHIVES = [("backstage/backstage", BACKSTAGE), ("backstage/demo", DEMO)]
SOURCES = [
    ("backstage/backstage", BACKSTAGE, path)
    for path in [
        "catalog-info.yaml", EXAMPLES + "all.yaml",
        EXAMPLES + "resources/artists-db-resource.yaml",
        *(EXAMPLES + f"components/{name}-component.yaml" for name in COMPONENTS),
    ]
] + [
    ("backstage/demo", DEMO, path)
    for path in ["catalog-info.yaml", "examples/ai-resources.yaml", "examples/mcp-server-api.yaml"]
]


def download(url, destination):
    destination.parent.mkdir(parents=True, exist_ok=True)
    if not destination.exists():
        temporary = destination.with_suffix(destination.suffix + ".part")
        with urlopen(url, timeout=60) as response, temporary.open("wb") as output:
            while chunk := response.read(128 * 1024):
                output.write(chunk)
        temporary.replace(destination)
    return destination


def download_source(root, source):
    repo, revision, path = source
    return download(
        f"https://raw.githubusercontent.com/{repo}/{revision}/{path}",
        root / "descriptors" / repo.split("/")[-1] / path,
    )


def evaluate(binary, sources):
    # Reviewed directly against the pinned files. Citation documents are one-based.
    artist = EXAMPLES + "components/artist-lookup-component.yaml"
    cases = [
        (["owner", "component:default/backstage"], "verified",
         [("group:default/cncf", "backstage/catalog-info.yaml", 1)]),
        (["owner", "component:default/backstage-demo"], "verified",
         [("group:backstage/maintainers", "demo/catalog-info.yaml", 1)]),
        (["owner", "component:default/zensical-demo"], "verified",
         [("group:backstage/maintainers", "demo/catalog-info.yaml", 2)]),
        (["owner", "component:default/playback-order"], "verified",
         [("user:default/guest", "backstage/" + EXAMPLES + "components/playback-order-component.yaml", 1)]),
        (["dependency", "component:default/artist-lookup", "resource:default/artists-db"],
         "verified", [("resource:default/artists-db", "backstage/" + artist, 1)]),
        (["dependents", "resource:default/artists-db"], "verified",
         [("component:default/artist-lookup", "backstage/" + artist, 1)]),
        (["dependency", "component:default/petstore", "resource:default/artists-db"],
         "unverified", []),
    ]
    command = [str(binary.resolve()), "catalog"]
    for source in sources:
        command.extend(["--source", str(source)])
    correct = 0
    for args, status, expected in cases:
        answer = json.loads(subprocess.check_output([*command, *args], text=True))
        actual = [
            (claim["value"], Path(citation["file"]).as_posix(), citation["document"])
            for claim in answer["claims"]
            for citation in claim["evidence"]
        ]
        valid = answer["status"] == status and len(actual) == len(expected) and all(
            actual_value == value and actual_file.endswith("/descriptors/" + file)
            and actual_document == document
            for (actual_value, actual_file, actual_document), (value, file, document)
            in zip(actual, expected)
        )
        correct += valid
        print(f"{'PASS' if valid else 'FAIL'} {' '.join(args)}")
        if not valid:
            print(json.dumps(answer))
    print(f"Public Backstage YAML: {correct}/{len(cases)} exact answers and citations")
    return correct == len(cases)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path("target/research-corpora"))
    parser.add_argument("--binary", type=Path)
    parser.add_argument("--archives", action="store_true")
    args = parser.parse_args()
    args.root = args.root.resolve()
    with ThreadPoolExecutor(max_workers=8) as executor:
        sources = list(executor.map(lambda source: download_source(args.root, source), SOURCES))
    print(f"{len(sources)} pinned YAML files, {sum(path.stat().st_size for path in sources):,} bytes")
    if args.archives:
        for repo, revision in ARCHIVES:
            archive = download(
                f"https://codeload.github.com/{repo}/tar.gz/{revision}",
                args.root / f"{repo.split('/')[-1]}-{revision}.tar.gz",
            )
            print(f"{archive.name}: {archive.stat().st_size:,} bytes")
    if args.binary and not evaluate(args.binary, sources):
        raise SystemExit(1)


if __name__ == "__main__":
    main()
