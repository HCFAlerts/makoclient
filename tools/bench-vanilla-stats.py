#!/usr/bin/env python3
"""Reads one in-process frame log and prints one JSON line (used by bench-vanilla.sh)."""
import argparse
import json
import os
import re
import statistics
import sys


def read_frametimes(directory):
    times = []
    header = {}
    path = os.path.join(directory, "frames.txt")
    try:
        with open(path, encoding="utf-8") as handle:
            for line in handle:
                if line.startswith("#"):
                    for item in line[1:].split():
                        key, _, value = item.partition("=")
                        header[key] = value
                    continue
                try:
                    times.append(float(line))
                except ValueError:
                    continue
    except OSError:
        pass
    return times, header


def percentile(sorted_values, fraction):
    if not sorted_values:
        return float("nan")
    index = min(len(sorted_values) - 1, int(len(sorted_values) * fraction))
    return sorted_values[index]


def low(times_desc, fraction):
    count = max(1, int(len(times_desc) * fraction + 0.999999))
    return 1000.0 / (sum(times_desc[:count]) / count)


def info_value(path, key):
    try:
        with open(path, encoding="utf-8") as handle:
            for line in handle:
                if line.startswith(key + "="):
                    return line.split("=", 1)[1].strip()
    except OSError:
        pass
    return None


def client_log_value(path, pattern):
    try:
        with open(path, encoding="utf-8", errors="replace") as handle:
            for line in handle:
                match = re.search(pattern, line)
                if match:
                    return match.group(1).strip()
    except OSError:
        pass
    return None


SUMMARY_FIELDS = [
    ("avg_fps", "avg FPS", 0),
    ("low_1pct_fps", "1 % low", 0),
    ("low_0_1pct_fps", "0.1 % low", 0),
    ("median_ms", "median ms", 2),
    ("p99_ms", "p99 ms", 2),
    ("cpu_percent_of_one_core", "CPU % of one core", 0),
    ("rss_mb", "RSS MB", 0),
]


def summary(paths):
    rows = []
    for path in paths:
        with open(path, encoding="utf-8") as handle:
            rows.extend(json.loads(line) for line in handle if line.strip())
    groups = {}
    for row in rows:
        key = (row["scene"], row["view"], row["kind"], row["display"])
        groups.setdefault(key, []).append(row)
    header = ["scene", "view", "client", "display", "runs", "quiet"] + [f[1] for f in SUMMARY_FIELDS]
    print("| " + " | ".join(header) + " |")
    print("|" + " --- |" * len(header))
    for key in sorted(groups):
        runs = groups[key]
        cells = [key[0], str(key[1]), key[2], key[3], str(len(runs)), f"{sum(r['quiet_at_start'] for r in runs)}/{len(runs)}"]
        for field, _, digits in SUMMARY_FIELDS:
            values = [r[field] for r in runs if r.get(field) is not None]
            cells.append(f"{statistics.median(values):.{digits}f}" if values else "-")
        print("| " + " | ".join(cells) + " |")


def main():
    if len(sys.argv) > 1 and sys.argv[1] == "summary":
        summary(sys.argv[2:])
        return
    parser = argparse.ArgumentParser()
    parser.add_argument("--tag", required=True)
    parser.add_argument("--kind", required=True)
    parser.add_argument("--view", type=int, required=True)
    parser.add_argument("--scene", required=True)
    parser.add_argument("--display", required=True)
    parser.add_argument("--dir", required=True)
    parser.add_argument("--load-start", default="")
    parser.add_argument("--load-end", default="")
    parser.add_argument("--quiet", default="true")
    args = parser.parse_args()

    times, header = read_frametimes(args.dir)
    wall = float(header.get("wall_s", 0) or 0)
    cpu_s = float(header.get("cpu_s", 0) or 0)
    rss_kb = float(header.get("rss_kb", 0) or 0)
    desc = sorted(times, reverse=True)
    asc = sorted(times)
    result = {
        "tag": args.tag,
        "kind": args.kind,
        "view": args.view,
        "scene": args.scene,
        "display": args.display,
        "quiet_at_start": args.quiet == "true",
        "load_start": args.load_start,
        "load_end": args.load_end,
        "frames": len(times),
        "cpu_percent_of_one_core": cpu_s / wall * 100.0 if wall else None,
        "rss_mb": rss_kb / 1024.0,
    }
    if times:
        total_ms = sum(times)
        result.update(
            {
                "avg_fps": len(times) / (total_ms / 1000.0),
                "low_1pct_fps": low(desc, 0.01),
                "low_0_1pct_fps": low(desc, 0.001),
                "median_ms": percentile(asc, 0.5),
                "p99_ms": percentile(asc, 0.99),
                "max_ms": desc[0],
            }
        )
    info = os.path.join(args.dir, "bench-info.txt")
    log = os.path.join(args.dir, "client.log")
    result["gl_renderer"] = info_value(info, "gl_renderer")
    result["java"] = info_value(info, "java")
    result["wgpu_adapter"] = client_log_value(log, r"graphics adapter: (.*)")
    result["present_mode"] = client_log_value(log, r"present mode (\w+)")
    print(json.dumps(result))


if __name__ == "__main__":
    main()
