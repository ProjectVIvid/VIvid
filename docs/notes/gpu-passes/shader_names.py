"""Read-only: map the log's 16-hex shader hashes to the game's shader names.

known-shaders.bin records: stage (1 byte), BLAKE3 of the container (32 bytes),
length (u32 LE), container. The log prints the first 8 bytes of that BLAKE3.
"""
import csv
import re
import sys

STAGES = ["vertex", "pixel", "domain", "hull", "geometry", "compute", "amplification", "mesh"]
NAME = re.compile(rb"\b(?:CS|PS|VS|MS|AS|GS|HS|DS)_[A-Za-z0-9_]{3,80}")

src, out = sys.argv[1], sys.argv[2]
rows = 0
with open(src, "rb") as f, open(out, "w", newline="") as o:
    w = csv.writer(o)
    w.writerow(["hash", "stage", "name"])
    while True:
        head = f.read(37)
        if len(head) < 37:
            break
        stage = head[0]
        h = head[1:33].hex()[:16]
        size = int.from_bytes(head[33:37], "little")
        body = f.read(size)
        if len(body) < size:
            break
        names = [m.group().decode() for m in NAME.finditer(body)]
        # the longest is usually the entry point's full name
        name = max(names, key=len) if names else ""
        name = re.sub(r"_[0-9a-f]{8}_(Wrapped|Wrap\w*)$|_Wrapped$", "", name)
        w.writerow([h, STAGES[stage] if stage < 8 else stage, name])
        rows += 1
print(rows, "shaders")
