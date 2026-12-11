"""Run report: turns a VIctory log into a summary of how the run played.

    python scripts/run-report.py                 the newest log
    python scripts/run-report.py <log>           that log
    python scripts/run-report.py <log> <older>   that log against an older one, side by side

Writes <log>.report.txt and <log>.timeline.csv beside the log and prints the report.

What it reads from the log (all printed by VIctory itself):
- every 5 s: fps, ms per frame and where the frame went, draws per frame, draws dropped (objects not
  drawn that interval, most often while their pipeline is still being built), textures waiting;
- every second: frame times (median, p95, p99, longest, frames over 50 and 100 ms);
- the texture queue: how many frames the oldest texture not uploaded yet has waited (pop-in);
- memory now: RAM committed, the card's memory in use against its budget;
- warnings that point at visible problems;
- PLAYER MARK lines: F7 (something loading late) and F8 (a graphical glitch) pressed in game.
Intervals with under 1,000 draws a frame (menus, loading screens, black screens) are kept apart from play.
"""
import csv
import glob
import os
import re
import statistics
import sys
from datetime import datetime

ANSI = re.compile(r"\x1b\[[0-9;]*m")
TS = re.compile(r"^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d+)Z")
NUM = r"([0-9.]+)"
FPS = re.compile(
    NUM + r" fps, " + NUM + r" ms/frame \(" + NUM + r" preparing: copies " + NUM + r" ms " + NUM + r" MB, textures "
    + NUM + r" ms " + NUM + r" MB; " + NUM + r" on the GPU; " + NUM + r" copying back " + NUM + r" MB\), (\d+) draws/frame, "
    r"dropped (\d+) draws or dispatches \((\d+) being made\)"
)
WAITING = re.compile(r"textures picked by index: (\d+) uploaded so far \((\d+) MB\), (\d+) waiting")
FRAME_TIMES = re.compile(
    r"frame times: (\d+) frames, median " + NUM + r" ms, p95 " + NUM + r", p99 " + NUM + r", longest " + NUM
    + r"; (\d+) over 50 ms, (\d+) over 100 ms"
)
QUEUE = re.compile(r"textures picked by index, the queue: (\d+) slots, (\d+) of them due \(the oldest not uploaded yet written (\d+) frames ago\), (\d+) waiting for their memory")
MEMORY = re.compile(r"memory now: committed (\d+) MB, the card's own (\d+) MB in use of a budget of (\d+) MB")
CARD_BUSY = re.compile(r"the card about (\d+)% busy")
SUBMIT = re.compile(r"preparing per frame, the submitting thread: " + NUM + r" ms")
MARK = re.compile(r"PLAYER MARK (\d+): ([a-z ]+)")
# The card's own time per frame (card meter, written about a second after the frames it measures).
CARD_MS = re.compile(r"card's time per frame by kind of list.*?: " + NUM + r" ms in the title's (\d+) lists.*?" + NUM
                     + r" ms in (\d+) of our lists that bring.*?" + NUM + r" ms in (\d+) of our compare")
# A frame held up for pipelines made on the spot.
PIPE_WAIT = re.compile(r"(?:this frame waited its most for them.*?waited_ms=|a pass over the screen was waited for.*? ms=)(\d+)")
# New card memory waited for: a running total, so its growth in a second is that second's wait.
MEM_WAIT = re.compile(r"new memory waited for \(VICTORY_WAIT_RESIDENT=0: not\), since the start: (\d+) times, " + NUM + r" ms")
# One frame takes 1/30 s at a steady 30.
FRAME_30 = 1000 / 30
# Warnings that point at things a player sees: (pattern, what it means).
SIGNS = [
    ("the card has no room for more; they wait", "video memory full: textures wait (blurry or missing detail)"),
    ("memory guard: a compile is put off", "RAM low: a pipeline build put off (objects missing until it is made)"),
    ("host pipeline not made", "a pipeline not made yet: its draws dropped (objects missing)"),
    ("changed after its upload", "a texture repainted after upload (stale or flickering texture)"),
    ("HERO LEAD", "a texture view in memory another texture was copied into (wrong texture)"),
    ("host memory pressure", "RAM pressure: texture prefetch limited (slower loading)"),
    ("E_OUTOFMEMORY", "out of memory"),
    ("device removed", "the graphics device was lost"),
    ("DEVICE_REMOVED", "the graphics device was lost"),
    ("panicked", "a crash in VIctory"),
]


def when(line):
    m = TS.match(line)
    return datetime.fromisoformat(m.group(1)[:26]) if m else None


def parse(path):
    run = {"path": path, "intervals": [], "seconds": [], "queue": [], "memory": [], "busy": [], "submit": [],
           "marks": [], "signs": {}, "first": None, "last": None, "switches": "", "card_ms": [], "pipe_waits": [],
           "mem_waits": []}
    with open(path, encoding="utf-8", errors="replace") as f:
        for raw in f:
            line = ANSI.sub("", raw)
            if line.startswith("# console="):
                run["switches"] = line.strip()
                continue
            t = when(line)
            if t is None:
                continue
            run["first"] = run["first"] or t
            run["last"] = t
            if (m := FPS.search(line)):
                v = [float(x) for x in m.groups()]
                w = WAITING.search(line)
                run["intervals"].append({
                    "t": t, "fps": v[0], "ms": v[1], "preparing": v[2], "copies_ms": v[3], "copies_mb": v[4],
                    "textures_ms": v[5], "textures_mb": v[6], "gpu_ms": v[7], "copy_back_ms": v[8],
                    "draws": int(v[10]), "dropped": int(v[11]), "being_made": int(v[12]),
                    "textures_waiting": int(w.group(3)) if w else 0,
                })
            elif (m := FRAME_TIMES.search(line)):
                n, med, p95, p99, longest, o50, o100 = m.groups()
                run["seconds"].append({"t": t, "frames": int(n), "median": float(med), "p95": float(p95), "p99": float(p99),
                                       "longest": float(longest), "over50": int(o50), "over100": int(o100)})
            elif (m := QUEUE.search(line)):
                run["queue"].append({"t": t, "slots": int(m.group(1)), "oldest_frames": int(m.group(3)), "waiting_memory": int(m.group(4))})
            elif (m := MEMORY.search(line)):
                run["memory"].append({"t": t, "committed": int(m.group(1)), "card": int(m.group(2)), "budget": int(m.group(3))})
            if (m := CARD_BUSY.search(line)):
                run["busy"].append((t, int(m.group(1))))
            if (m := SUBMIT.search(line)):
                run["submit"].append((t, float(m.group(1))))
            if (m := CARD_MS.search(line)):
                run["card_ms"].append((t, float(m.group(1)) + float(m.group(3)) + float(m.group(5)), int(m.group(2))))
            if (m := PIPE_WAIT.search(line)):
                run["pipe_waits"].append((t, int(m.group(1))))
            if (m := MEM_WAIT.search(line)):
                run["mem_waits"].append((t, float(m.group(2))))
            if (m := MARK.search(line)):
                run["marks"].append((t, int(m.group(1)), m.group(2)))
            if " WARN " in line or " ERROR " in line or "panicked" in line:
                for pattern, meaning in SIGNS:
                    if pattern in line:
                        run["signs"].setdefault(meaning, []).append(t)
                        break
    return run


def pct(values, p):
    if not values:
        return None
    s = sorted(values)
    return s[min(len(s) - 1, int(round(p / 100 * (len(s) - 1))))]


def fmt(v, unit="", digits=1):
    return "-" if v is None else f"{v:.{digits}f}{unit}"


def near(items, t, seconds, key=lambda x: x["t"]):
    return [x for x in items if abs((key(x) - t).total_seconds()) <= seconds]


def summary(run):
    play = [i for i in run["intervals"] if i["draws"] >= 1000]
    other = [i for i in run["intervals"] if i["draws"] < 1000]
    play_times = [s for s in run["seconds"] if any(abs((s["t"] - i["t"]).total_seconds()) <= 5 for i in play)]
    copies = [i["copies_mb"] for i in play]
    heavy_line = 2 * statistics.median(copies) if copies else 0
    heavy = [i for i in play if i["copies_mb"] > heavy_line or i["textures_mb"] > 80]
    steady = [i for i in play if i not in heavy]
    s = {}
    s["length_min"] = (run["last"] - run["first"]).total_seconds() / 60 if run["first"] else 0
    s["play_min"] = len(play) * 5 / 60
    s["menu_min"] = len(other) * 5 / 60
    fps = [i["fps"] for i in play]
    s["fps_median"] = pct(fps, 50)
    s["fps_low10"] = pct(fps, 10)
    s["fps_high90"] = pct(fps, 90)
    s["fps_steady"] = pct([i["fps"] for i in steady], 50)
    s["fps_loading"] = pct([i["fps"] for i in heavy], 50)
    s["heavy_share"] = 100 * len(heavy) / len(play) if play else 0
    frames = sum(x["frames"] for x in play_times)
    s["frames"] = frames
    s["over100"] = sum(x["over100"] for x in play_times)
    s["over50"] = sum(x["over50"] for x in play_times)
    s["longest"] = max((x["longest"] for x in play_times), default=None)
    s["p99_ms"] = pct([x["p99"] for x in play_times if x["frames"] > 0], 50)
    s["stutter_per_min"] = s["over100"] / s["play_min"] if s["play_min"] else 0
    s["dropped_per_interval"] = statistics.mean([i["dropped"] for i in play]) if play else 0
    s["being_made_max"] = max((i["being_made"] for i in play), default=0)
    s["waiting_median"] = pct([i["textures_waiting"] for i in play], 50)
    s["waiting_max"] = max((i["textures_waiting"] for i in play), default=0)
    s["oldest_median"] = pct([q["oldest_frames"] for q in run["queue"]], 50)
    s["oldest_max"] = max((q["oldest_frames"] for q in run["queue"]), default=0)
    s["card_peak"] = max((m["card"] for m in run["memory"]), default=None)
    s["card_budget"] = max((m["budget"] for m in run["memory"]), default=None)
    s["ram_peak"] = max((m["committed"] for m in run["memory"]), default=None)
    s["busy_median"] = pct([b for _, b in run["busy"]], 50)
    s["submit_median"] = pct([v for _, v in run["submit"]], 50)
    return s, play, heavy


ROWS = [
    ("Run length (min)", "length_min", 1), ("Playing (min, 1,000+ draws a frame)", "play_min", 1),
    ("Menus / loading screens (min)", "menu_min", 1),
    ("FPS median while playing", "fps_median", 1), ("FPS low (10th percentile of 5 s)", "fps_low10", 1),
    ("FPS high (90th percentile of 5 s)", "fps_high90", 1), ("FPS, steady stretches", "fps_steady", 1),
    ("FPS, heavy loading stretches", "fps_loading", 1), ("Share of play that is heavy loading (%)", "heavy_share", 0),
    ("Frames over 100 ms (stutters)", "over100", 0), ("Stutters per minute of play", "stutter_per_min", 1),
    ("Frames over 50 ms", "over50", 0), ("Longest frame (ms)", "longest", 0), ("Typical 1% frame time (ms)", "p99_ms", 0),
    ("Draws dropped per 5 s (objects not drawn)", "dropped_per_interval", 0),
    ("Most pipelines being built at once", "being_made_max", 0),
    ("Textures waiting, median / max", ("waiting_median", "waiting_max"), 0),
    ("Oldest texture not uploaded, frames (median / max)", ("oldest_median", "oldest_max"), 0),
    ("Video memory peak / budget (MB)", ("card_peak", "card_budget"), 0), ("RAM committed peak (MB)", "ram_peak", 0),
    ("Graphics card busy (median %)", "busy_median", 0), ("Submitting thread per frame (median ms)", "submit_median", 1),
]


def value(s, key, digits):
    if isinstance(key, tuple):
        return " / ".join(fmt(s[k], digits=digits) for k in key)
    return fmt(s[key], digits=digits)


def why_slow(run, play):
    """Every second of play below a steady 30 (its frames over 1/30 s at the 95th percentile), and what held it up:
    the graphics card (its own work over 1/30 s a frame), the port's preparing on the CPU (over 1/30 s), both,
    or a one-off: pipelines made on the spot, new card memory waited for, or streaming."""
    def within(items, t, before, after):
        return [x for x in items if -before <= (x[0] - t).total_seconds() <= after]
    play_secs = [s for s in run["seconds"] if any(abs((s["t"] - i["t"]).total_seconds()) <= 5 for i in play) and s["frames"] > 0]
    slow = [s for s in play_secs if s["p95"] > FRAME_30 + 1]
    causes = {}
    hitch_causes = {}
    mem = run["mem_waits"]
    for s in slow:
        t = s["t"]
        card = [v for _, v, lists in within(run["card_ms"], t, 0, 2.5) if lists >= 10]
        prep = [v for _, v in within(run["submit"], t, 1, 1)]
        card_v = max(card) if card else None
        prep_v = max(prep) if prep else None
        pipe = within(run["pipe_waits"], t, 1, 0.5)
        grew = 0.0
        before = [v for (u, v) in mem if (t - u).total_seconds() >= 0.5]
        after = [v for (u, v) in mem if (u - t).total_seconds() >= -0.5]
        if before and after:
            grew = max(0.0, after[0] - before[-1])
        loading = any(abs((i["t"] - t).total_seconds()) <= 5 and (i["textures_mb"] > 80) for i in play)
        if s["longest"] >= 100:
            if pipe:
                why = "pipelines made on the spot"
            elif grew >= 50:
                why = "new card memory waited for"
            elif loading:
                why = "streaming (heavy texture loading)"
            else:
                why = "other (one long frame)"
            hitch_causes[why] = hitch_causes.get(why, 0) + s["over100"]
        gpu = card_v is not None and card_v > FRAME_30 - 2
        cpu = prep_v is not None and prep_v > FRAME_30 - 2
        if gpu and cpu:
            kind = "both the graphics card and the CPU side"
        elif gpu:
            kind = "the graphics card"
        elif cpu:
            kind = "the CPU side (the port's preparing)"
        elif s["longest"] >= 100:
            kind = "one-off long frames (see below)"
        else:
            kind = "neither alone (they wait on each other)"
        causes[kind] = causes.get(kind, 0) + 1
    card_all = [v for _, v, lists in run["card_ms"] if lists >= 10]
    prep_all = [v for t, v in run["submit"] if any(abs((t - i["t"]).total_seconds()) <= 5 for i in play)]
    out = ["Why play fell below 30 fps (each second whose 95th-percentile frame took over 1/30 s):"]
    out.append(f"  seconds of play: {len(play_secs)}, below a steady 30: {len(slow)} ({100 * len(slow) / max(1, len(play_secs)):.0f} %)")
    out.append(f"  graphics card's work per frame: median {fmt(pct(card_all, 50))} ms, 90th percentile {fmt(pct(card_all, 90))} ms")
    out.append(f"  CPU side (preparing) per frame: median {fmt(pct(prep_all, 50))} ms, 90th percentile {fmt(pct(prep_all, 90))} ms")
    out.append(f"  (a steady 30 needs both under {FRAME_30:.1f} ms)")
    out.append("  held up by:")
    for kind, n in sorted(causes.items(), key=lambda kv: -kv[1]):
        out.append(f"    {100 * n / max(1, len(slow)):5.1f} %  {kind}  ({n} s)")
    out.append("  frames over 100 ms, by what was going on:")
    if not hitch_causes:
        out.append("    none")
    for why, n in sorted(hitch_causes.items(), key=lambda kv: -kv[1]):
        out.append(f"    {n:6}  {why}")
    return out


def report(run, older=None):
    s, play, heavy = summary(run)
    out = [f"Run report: {os.path.basename(run['path'])}"]
    if older:
        so, _, _ = summary(older)
        out.append(f"  against:   {os.path.basename(older['path'])}")
        out.append("")
        out.append(f"{'':52}{'this run':>14}{'older run':>14}")
        for label, key, d in ROWS:
            out.append(f"{label:52}{value(s, key, d):>14}{value(so, key, d):>14}")
    else:
        out.append("")
        for label, key, d in ROWS:
            out.append(f"{label:52}{value(s, key, d):>14}")
    out.append("")
    out.append("Signs of visible problems (warnings in the log):")
    if not run["signs"]:
        out.append("  none")
    for meaning, times in sorted(run["signs"].items(), key=lambda kv: -len(kv[1])):
        first = times[0].strftime("%H:%M:%S")
        out.append(f"  {len(times):6}x  {meaning}  (first at {first})")
    out.append("")
    out.append("Player marks (F7 late loading, F8 graphical glitch), with what the frames were doing within 10 s:")
    if not run["marks"]:
        out.append("  none pressed")
    for t, n, what in run["marks"]:
        around = near(run["intervals"], t, 10)
        q = near(run["queue"], t, 10)
        signs = [m for m, ts in run["signs"].items() if any(abs((x - t).total_seconds()) <= 10 for x in ts)]
        fps = ", ".join(f"{i['fps']:.1f}" for i in around) or "-"
        waiting = max((i["textures_waiting"] for i in around), default=0)
        dropped = max((i["dropped"] for i in around), default=0)
        copies = max((i["copies_mb"] for i in around), default=0)
        oldest = max((x["oldest_frames"] for x in q), default=0)
        out.append(f"  #{n} {t.strftime('%H:%M:%S')} {what}: fps {fps}; textures waiting up to {waiting}, oldest waited "
                   f"{oldest} frames; draws dropped up to {dropped}; copies up to {copies:.0f} MB per frame")
        for m in signs:
            out.append(f"       nearby: {m}")
    out.append("")
    out.extend(why_slow(run, play))
    out.append("")
    out.append("Worst stretches of play (5 s each, slowest first):")
    for i in sorted(play, key=lambda i: i["fps"])[:8]:
        tag = "heavy loading" if i in heavy else "steady"
        out.append(f"  {i['t'].strftime('%H:%M:%S')}  {i['fps']:5.1f} fps  {i['ms']:6.1f} ms/frame ({tag}: copies {i['copies_mb']:.0f} MB, "
                   f"textures {i['textures_mb']:.0f} MB, {i['dropped']} draws dropped, {i['textures_waiting']} textures waiting)")
    out.append("")
    out.append(f"Switches: {run['switches'][:600]}")
    return "\n".join(out)


def timeline(run, path):
    with open(path, "w", newline="", encoding="utf-8") as f:
        w = csv.writer(f)
        keys = ["fps", "ms", "preparing", "copies_ms", "copies_mb", "textures_ms", "textures_mb", "gpu_ms", "copy_back_ms",
                "draws", "dropped", "being_made", "textures_waiting"]
        w.writerow(["time"] + keys + ["marks"])
        for i in run["intervals"]:
            marks = "; ".join(f"#{n} {what}" for t, n, what in run["marks"] if 0 <= (i["t"] - t).total_seconds() < 5)
            w.writerow([i["t"].strftime("%H:%M:%S")] + [i[k] for k in keys] + [marks])


def newest():
    here = os.path.dirname(os.path.abspath(__file__))
    homes = [os.environ.get("VICTORY_HOME", ""), os.path.join(here, "..", "..", "VIctoryData")]
    logs = [p for h in homes if h for p in glob.glob(os.path.join(h, "logs", "victory-*.log"))]
    if not logs:
        sys.exit("no logs found: give a log's path")
    return max(logs, key=os.path.getmtime)


def main():
    args = sys.argv[1:]
    path = args[0] if args else newest()
    run = parse(path)
    older = parse(args[1]) if len(args) > 1 else None
    text = report(run, older)
    base = os.path.splitext(path)[0]
    with open(base + ".report.txt", "w", encoding="utf-8") as f:
        f.write(text + "\n")
    timeline(run, base + ".timeline.csv")
    print(text)


if __name__ == "__main__":
    main()
