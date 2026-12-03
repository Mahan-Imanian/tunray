"""Prints min, median, max and run count for each client and measurement.

Input is a CSV with the columns: client, version, measurement, run, ms, note.
A row whose ms is empty counts as a failed run and is listed, not averaged.
"""

import argparse
import csv
import statistics
from collections import defaultdict


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("results", help="results CSV, see results-template.csv")
    args = ap.parse_args()

    groups, failed = defaultdict(list), defaultdict(int)
    with open(args.results, newline="", encoding="utf-8") as f:
        for row in csv.DictReader(f):
            key = (row["measurement"], f'{row["client"]} {row["version"]}')
            if row["ms"].strip():
                groups[key].append(float(row["ms"]))
            else:
                failed[key] += 1

    print("| Measurement | Client | Runs | Min ms | Median ms | Max ms | Failed |")
    print("|---|---|---|---|---|---|---|")
    for key in sorted(set(groups) | set(failed)):
        v = groups.get(key, [])
        if v:
            print(f"| {key[0]} | {key[1]} | {len(v)} | {min(v):,.0f} | {statistics.median(v):,.0f} | {max(v):,.0f} | {failed.get(key, 0)} |")
        else:
            print(f"| {key[0]} | {key[1]} | 0 | | | | {failed.get(key, 0)} |")


if __name__ == "__main__":
    main()
