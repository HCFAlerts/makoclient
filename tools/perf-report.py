#!/usr/bin/env python3
import argparse
import json
import os
import sys
from collections import Counter, defaultdict


def newest(path):
    if not os.path.isdir(path):
        return path
    files = [
        os.path.join(path, name)
        for name in os.listdir(path)
        if name.endswith(".jsonl")
    ]
    if not files:
        sys.exit(f"no .jsonl files in {path}")
    return max(files, key=os.path.getmtime)


def read(path):
    rows = []
    with open(path, encoding="utf-8") as handle:
        for line in handle:
            line = line.strip()
            if not line:
                continue
            try:
                rows.append(json.loads(line))
            except json.JSONDecodeError:
                continue
    return rows


def average(values):
    return sum(values) / len(values) if values else 0.0


def gpu_report(start, spikes, minutes, top):
    gpu = (start or {}).get("gpu")
    if gpu:
        print(
            "gpu: {adapter} ({backend}, {device_type}), driver {driver}, "
            "present mode {present_mode}, timing {timing}".format(
                **{key: gpu.get(key, "?") for key in
                   ("adapter", "backend", "device_type", "driver", "present_mode", "timing")}
            )
        )

    mean = defaultdict(float)
    frames = 0
    total = 0.0
    for row in minutes:
        count = row.get("gpu_frames", 0)
        if not count:
            continue
        frames += count
        total += row.get("gpu_ms", 0.0) * count
        for name, ms in row.get("gpu_pass_mean", {}).items():
            mean[name] += ms * count

    timed = [s for s in spikes if "gpu_passes" in s]
    in_spikes = defaultdict(float)
    for spike in timed:
        for name, ms in spike["gpu_passes"].items():
            in_spikes[name] += ms

    if not frames and not timed:
        return
    names = set(mean) | set(in_spikes)
    order = sorted(names, key=lambda n: -(mean[n] / frames if frames else in_spikes[n]))
    print("\ngpu time per pass (mean from the minute lines, average in spike frames)")
    print(f"  {'mean ms':>9}  {'spike ms':>9}  pass")
    for name in order:
        m = f"{mean[name] / frames:9.3f}" if frames else f"{'-':>9}"
        s = f"{in_spikes[name] / len(timed):9.3f}" if timed else f"{'-':>9}"
        print(f"  {m}  {s}  {name}")
    m = f"{total / frames:9.3f}" if frames else f"{'-':>9}"
    s = f"{average([sp.get('gpu_ms', 0.0) for sp in timed]):9.3f}" if timed else f"{'-':>9}"
    print(f"  {m}  {s}  gpu frame total")
    print(f"  ({frames} timed frames in minute lines, {len(timed)} of {len(spikes)} spike lines have gpu times)")


def report(rows, top):
    start = next((r for r in rows if r.get("kind") == "start"), None)
    spikes = [r for r in rows if r.get("kind") == "spike"]
    minutes = [r for r in rows if r.get("kind") == "minute"]
    summary = next((r for r in reversed(rows) if r.get("kind") == "summary"), None)

    if summary:
        print(
            "frames {frames}, {avg_fps:.0f} fps average, median {median_ms:.2f} ms, "
            "1% low {low1_fps:.0f} fps, 0.1% low {low01_fps:.0f} fps, "
            "worst {worst_ms:.1f} ms, {spikes} spikes in {seconds:.0f} s".format(**summary)
        )
        causes = summary.get("spike_causes", {})
        if causes:
            print("\nspikes by cause (all spikes, from the summary)")
            for name, count in sorted(causes.items(), key=lambda kv: -kv[1])[:top]:
                print(f"  {count:6d}  {name}")
    else:
        print("no summary line (the game did not close cleanly); using the lines found")

    if not spikes:
        print("\nno spike lines")
    else:
        by_cause = Counter(s.get("cause", "?") for s in spikes)
        cost = defaultdict(float)
        for spike in spikes:
            extra = spike.get("ms", 0.0) - spike.get("median_ms", 0.0)
            cost[spike.get("cause", "?")] += max(extra, 0.0)
        print(f"\nspike lines written: {len(spikes)}")
        print("top causes of slow frames (extra time over the median)")
        for name, extra in sorted(cost.items(), key=lambda kv: -kv[1])[:top]:
            print(f"  {extra:9.1f} ms over  {by_cause[name]:5d} spikes  {name}")

        stage_total = defaultdict(float)
        for spike in spikes:
            for name, ms in spike.get("stages", {}).items():
                stage_total[name] += ms
        print("\nstage time inside spike frames")
        for name, ms in sorted(stage_total.items(), key=lambda kv: -kv[1])[:top]:
            print(f"  {ms:9.1f} ms  {name}")

        print("\nspikes by situation")
        gui = Counter(bool(s.get("ctx", {}).get("gui")) for s in spikes)
        print(f"  gui open: {gui[True]}, gui closed: {gui[False]}")
        crowd = [s.get("ctx", {}).get("players", 0) for s in spikes]
        pending = [s.get("ctx", {}).get("mesh_pending", 0) for s in spikes]
        print(
            f"  average players loaded: {average(crowd):.0f}, "
            f"average chunks waiting for meshing: {average(pending):.1f}"
        )
        meshes = [s.get("sec", {}).get("meshes", 0) for s in spikes]
        packets = [s.get("sec", {}).get("packets", 0) for s in spikes]
        print(
            f"  average chunk meshes per second: {average(meshes):.1f}, "
            f"average packets per second: {average(packets):.0f}"
        )

        worst = sorted(spikes, key=lambda s: -s.get("ms", 0.0))[:top]
        print("\nworst frames")
        for spike in worst:
            tops = ", ".join(f"{n} {ms:.1f}" for n, ms in spike.get("top", []))
            print(f"  t={spike.get('t', 0):8.1f}s {spike.get('ms', 0):7.1f} ms  {tops}")

    if minutes:
        packet_total = Counter()
        for row in minutes:
            for name, count in row.get("packet_types", {}).items():
                packet_total[name] += count
        if packet_total:
            print("\nbusiest packet types (from the minute lines)")
            for name, count in packet_total.most_common(top):
                print(f"  {count:8d}  {name}")
        stage_mean = defaultdict(list)
        for row in minutes:
            for name, ms in row.get("stage_mean", {}).items():
                stage_mean[name].append(ms)
        if stage_mean:
            print("\nmean time per frame by stage (from the minute lines)")
            for name, values in sorted(stage_mean.items(), key=lambda kv: -average(kv[1]))[:top]:
                print(f"  {average(values):7.2f} ms  {name}")

    print()
    gpu_report(start, spikes, minutes, top)


def main():
    parser = argparse.ArgumentParser(description="Print the top causes of slow frames from a Mako perf file.")
    parser.add_argument("path", help="a .jsonl file or the perf folder (newest file is used)")
    parser.add_argument("--top", type=int, default=8)
    args = parser.parse_args()
    path = newest(args.path)
    print(path)
    report(read(path), args.top)


if __name__ == "__main__":
    main()
