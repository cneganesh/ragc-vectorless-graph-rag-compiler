"""A deterministic reference implementation for explicit release-event questions."""

import json
from pathlib import Path
import re

FACTS = Path(__file__).resolve().parents[1] / "tests/fixtures/release-facts/facts.json"
PRODUCT = r"(?P<product>python|kubernetes)"
RELEASE = r"v?(?P<release>[0-9]+\.[0-9]+)"
SUBJECT = r"(?P<subject>[a-z0-9][a-z0-9./_-]*(?: [a-z0-9][a-z0-9./_-]*)*)"
PATTERNS = tuple(map(re.compile, (
    rf"{PRODUCT} {RELEASE}: {SUBJECT}",
    rf"what changed for {SUBJECT} in {PRODUCT} {RELEASE}",
    rf"in {PRODUCT} {RELEASE}, what happened to {SUBJECT}",
)))
HELP = (
    "Ask about one release and one exact item, for example Python 3.12: distutils. "
    "For Kubernetes include the API version, for example Kubernetes 1.25: batch/v1beta1 CronJob."
)


def parse_question(question):
    question = " ".join(question.lower().replace("`", "").split()).rstrip("?")
    for pattern in PATTERNS:
        if match := pattern.fullmatch(question):
            return match["product"], match["release"], match["subject"]
    return None


class ReleaseFacts:
    def __init__(self, rows):
        self.by_key = {}
        for row in rows:
            key = row["product"], row["release"], row["subject"]
            if key in self.by_key:
                raise ValueError(f"Duplicate release fact for {key}")
            self.by_key[key] = row

    @classmethod
    def load(cls, path=FACTS):
        return cls(json.loads(path.read_bytes()))

    def answer(self, question):
        key = parse_question(question)
        if key is None or (key[0] == "kubernetes" and "/" not in key[2]):
            return {"status": "clarify", "message": HELP}
        row = self.by_key.get(key)
        if row is None:
            return {"status": "unverified", "message": "No curated release event matches that exact item and release."}
        return {
            "status": "verified",
            "product": row["product"],
            "release": row["release"],
            "subject": row["subject"],
            "event": row["event"],
            "message": row["text"],
            "evidence": row["id"],
            "citations": [row["citation"]],
        }