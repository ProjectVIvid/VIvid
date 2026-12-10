"""Read-only: rank the title's GPU work groups (cardmeter lines) by card ms in heavy frames, with names."""
import csv
import re
import sys
from collections import defaultdict

names_csv, minimum, logs = sys.argv[1], float(sys.argv[2]), sys.argv[3:]
names = {}
with open(names_csv) as f:
    for r in csv.DictReader(f):
        names[r["hash"]] = r["name"] or "?"

ansi = re.compile(r"\x1b\[[0-9;]*m")
head = re.compile(r"card time of the title's lists by what they bind, per frame over \d+ frames: ([0-9.]+) ms")
row = re.compile(r"cardmeter:\s+card\s+([0-9.]+) ms a frame in\s+([0-9.]+) lists: (\d+) pipelines?: (.*)$")
hashes = re.compile(r"(vertex|pixel|compute|mesh|amplification) ([0-9a-f]{16})")

sums = defaultdict(float)
seen = defaultdict(int)
info = {}
windows = 0
totals = []
for path in logs:
    take = False
    with open(path, encoding="utf-8", errors="replace") as f:
        for line in f:
            line = ansi.sub("", line)
            m = head.search(line)
            if m:
                total = float(m.group(1))
                take = total >= minimum
                if take:
                    windows += 1
                    totals.append(total)
                continue
            if not take:
                continue
            m = row.search(line)
            if not m:
                take = take and "cardmeter:   card" in line
                continue
            ms, count, groups = float(m.group(1)), m.group(3), m.group(4)
            hs = hashes.findall(groups)
            key = groups
            sums[key] += ms
            seen[key] += 1
            labels = []
            for stage, h in hs:
                if stage == "vertex":
                    continue
                labels.append(names.get(h, "not in store") + f" ({h})")
            info[key] = (count, labels)

print(f"heavy windows (title >= {minimum} ms): {windows}; their mean title card time {sum(totals)/max(len(totals),1):.1f} ms")
ranked = sorted(sums, key=lambda k: sums[k] / windows, reverse=True)
for k in ranked[:30]:
    count, labels = info[k]
    print(f"{sums[k]/windows:6.2f} ms/frame (in {seen[k]:3d}/{windows} windows) {count:>3} pipelines: " + " / ".join(labels))
