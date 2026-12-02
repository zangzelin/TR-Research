"""Standalone synthetic batch for the Research panel. Never submits an experiment."""
import argparse
import json
import math
import statistics
from datetime import datetime, timezone
from pathlib import Path


def evaluate():
    # Frozen toy protocol: four targets, mean absolute error, lower is better.
    targets = [2, 4, 6, 8]
    expected = {"constant": 3.0, "linear": 0.0}
    candidates = {"constant": [2] * 4, "linear": [2 * i for i in range(1, 5)]}
    results = {}
    for name, predictions in candidates.items():
        if len(predictions) != len(targets):
            raise ValueError("Incomplete prediction set")
        score = statistics.mean(abs(y - p) for y, p in zip(targets, predictions))
        if not math.isfinite(score) or score != expected[name]:
            raise ValueError(f"Unexpected synthetic result for {name}")
        results[name] = {"mae": score, "cases": len(targets)}
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="A new directory; existing paths are refused")
    parser.add_argument("--project", default="example-project", help="The local demo project's ID")
    args = parser.parse_args()
    if not (1 <= len(args.project) <= 128 and args.project.isascii() and all(c.isalnum() or c in '_-' for c in args.project)):
        parser.error("Expected a project identifier, not a file path")
    scores = evaluate()
    snapshot = {"schemaVersion": 1, "campaignId": "synthetic-linear-demo", "targetPerTask": 2,
                "updatedAt": datetime.now(timezone.utc).isoformat(), "tasks": {"toy": {
                    "projectId": args.project, "blocked": None, "rounds": {
                        str(i): {"phase": "settled", "experimentId": None, "runId": None,
                                 "terminal": {"evidenceStatus": "verified"}}
                        for i, _ in enumerate(scores, 1)}}}}
    args.output.mkdir(mode=0o700, exist_ok=False)
    for filename, data in [("scores.json", scores), ("state.json", snapshot)]:
        (args.output / filename).write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(scores))


if __name__ == "__main__":
    main()
