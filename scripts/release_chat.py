"""Run the release-fact chatbot interactively or request one JSON response."""

import argparse
import json

from release_facts import HELP, ReleaseFacts


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--question", help="Print one JSON response")
    args = parser.parse_args()
    bot = ReleaseFacts.load()
    if args.question is not None:
        print(json.dumps(bot.answer(args.question)))
        return
    print("RAGC release notes chat. Type /quit to exit.")
    print(HELP)
    while True:
        try:
            question = input("You> ").strip()
        except (EOFError, KeyboardInterrupt):
            break
        if question == "/quit":
            break
        if not question:
            continue
        result = bot.answer(question)
        print(f"RAGC [{result['status']}] {result['message']}")
        for citation in result.get("citations", []):
            print(citation)


if __name__ == "__main__":
    main()