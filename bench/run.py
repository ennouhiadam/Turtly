"""Run the Turtly benchmark suite.

Each workload runs once to warm the file cache, then seven measured times
are taken with process startup included. The suite reports the median,
minimum, maximum, and peak resident memory for every runtime.

Usage:
    python3 bench/run.py
    python3 bench/run.py --runs 9 --turtly ./target/release/turtly
"""

import argparse
import os
import platform
import shutil
import statistics
import subprocess
import sys
import time
from datetime import datetime
from pathlib import Path


ROOT = Path(__file__).resolve().parent.parent

CASES = [
    ("fibonacci", "fib", "recursive fib(32)", "2178309"),
    ("loop", "loop", "10,000,000 while-loop iterations", "49999995000000"),
    ("text", "text", "append 100,000 single-character pieces", "100000"),
    ("collections", "collections", "append 1,000,000 numbers, then sum them", "499999500000"),
    ("startup", "hello", "print one line, process startup included", "Hello, World!"),
]

RUNTIME_COMMANDS = {
    "python3": ["python3", "--version"],
    "lua": ["lua", "-v"],
    "node": ["node", "--version"],
    "qjs": ["qjs", "-h"],
}

JIT_RUNTIMES = {"node"}


def read_first_line(command):
    try:
        result = subprocess.run(command, capture_output=True, text=True, timeout=10)
    except (OSError, subprocess.SubprocessError):
        return "not available"
    text = (result.stdout or result.stderr).strip().splitlines()
    return text[0] if text else "not available"


def read_file(path):
    try:
        return Path(path).read_text(encoding="utf-8").strip()
    except OSError:
        return "unknown"


def find_runtimes(turtly_path):
    runtimes = {"turtly": str(Path(turtly_path).resolve())}
    for name in ("python3", "lua", "node", "qjs"):
        path = shutil.which(name)
        if path:
            runtimes[name] = path
    return runtimes


def program_for(runtime, key):
    if runtime == "python3" and key == "collections":
        return ROOT / "bench" / "collections_case.py"
    suffix = {
        "turtly": ".trtl",
        "python3": ".py",
        "lua": ".lua",
        "node": ".js",
        "qjs": ".js",
    }[runtime]
    return ROOT / "bench" / (key + suffix)


def measure(command, runs):
    subprocess.run(command, capture_output=True, text=True, check=True)
    samples = []
    for _ in range(runs):
        start = time.perf_counter()
        result = subprocess.run(command, capture_output=True, text=True)
        elapsed = time.perf_counter() - start
        if result.returncode != 0:
            raise RuntimeError("command failed: " + " ".join(command))
        samples.append(elapsed)
    return {
        "median": statistics.median(samples),
        "minimum": min(samples),
        "maximum": max(samples),
        "samples": samples,
    }


def peak_memory_kib(command):
    time_tool = shutil.which("time")
    if not time_tool:
        return None
    result = subprocess.run(
        [time_tool, "-f", "%M", *command],
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        return None
    for line in reversed(result.stderr.strip().splitlines()):
        line = line.strip()
        if line.isdigit():
            return int(line)
    return None


def ratio(value, baseline):
    return value / baseline if baseline else float("inf")


def format_seconds(value):
    return f"{value:8.4f} s"


def format_ratio(value):
    if value >= 10:
        return f"{value:8.2f}x"
    return f"{value:8.3f}x"


def system_details(turtly_path, runtimes, runs):
    model = ""
    for line in read_file("/proc/cpuinfo").splitlines():
        if line.startswith("model name"):
            model = line.split(":", 1)[1].strip()
            break
    memory = read_file("/proc/meminfo")
    memory_total = "unknown"
    for line in memory.splitlines():
        if line.startswith("MemTotal:"):
            memory_total = line.split(":", 1)[1].strip()
            break
    try:
        load = float(read_file("/proc/loadavg").split()[0])
    except (ValueError, IndexError):
        load = 0.0
    try:
        ac = read_file("/sys/class/power_supply/AC/online")
        power = "mains" if ac == "1" else "battery"
    except OSError:
        power = "unknown"
    governor = read_file("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor")
    os_name = "unknown"
    for line in read_file("/etc/os-release").splitlines():
        if line.startswith("PRETTY_NAME="):
            os_name = line.split("=", 1)[1].strip('"')
            break
    lines = [
        "Machine",
        "  CPU: " + (model or "unknown"),
        "  Logical CPUs: " + str(os.cpu_count() or "unknown"),
        "  Memory: " + memory_total,
        "  Operating system: " + os_name,
        "  Kernel: " + platform.release(),
        "  Rust: " + read_first_line(["rustc", "--version"]),
        "  Turtly: " + read_first_line([turtly_path, "--version"]),
        "",
        "Conditions",
        f"  Date: {datetime.now().strftime('%Y-%m-%d %H:%M:%S')}",
        f"  Load average (1 minute): {load:.2f}",
        f"  Power source: {power}",
        f"  CPU governor: {governor}",
        f"  Measured runs per case: {runs}",
        "",
        "Runtimes",
    ]
    for name, command in RUNTIME_COMMANDS.items():
        if name in runtimes:
            lines.append(f"  {name}: {read_first_line(command)}")
    return lines, load


def print_table(title, rows, baseline_label):
    print()
    print(title)
    print("-" * len(title))
    header = f"{'runtime':<12}{'median':>11}{'min':>11}{'max':>11}{'ratio':>12}{'peak RSS':>12}"
    print(header)
    print("-" * len(header))
    for name, data in rows:
        memory = data.get("memory")
        memory_text = f"{memory / 1024:.1f} MiB" if memory else "n/a"
        print(
            f"{name:<12}{format_seconds(data['median']):>11}"
            f"{format_seconds(data['minimum']):>11}"
            f"{format_seconds(data['maximum']):>11}"
            f"{format_ratio(ratio(data['median'], baseline_label)):>12}"
            f"{memory_text:>12}"
        )


def main():
    parser = argparse.ArgumentParser(description="Turtly benchmark suite")
    parser.add_argument("--turtly", default="target/release/turtly", help="path to the Turtly binary")
    parser.add_argument("--runs", type=int, default=7, help="measured runs per case (default 7)")
    parser.add_argument("--no-warn", action="store_true", help="suppress the load-average warning")
    args = parser.parse_args()

    turtly_path = Path(args.turtly)
    if not turtly_path.is_absolute():
        turtly_path = (ROOT / turtly_path).resolve()
    if not turtly_path.exists():
        print("Turtly binary not found: " + str(turtly_path), file=sys.stderr)
        print("Build it with: cargo build --release", file=sys.stderr)
        return 2

    runtimes = find_runtimes(turtly_path)
    details, load = system_details(str(turtly_path), runtimes, args.runs)
    print("\n".join(details))
    if load > 1.0 and not args.no_warn:
        print()
        print("WARNING: load average is above 1.0; timings may be noisy.", file=sys.stderr)

    results = {}
    failures = 0

    for case_name, key, description, expected in CASES:
        print()
        print("=" * 78)
        print(f"CASE {case_name}: {description}")
        print("=" * 78)
        case = {}
        for runtime, runtime_path in runtimes.items():
            program = program_for(runtime, key)
            if not program.exists():
                print(f"  {runtime:<10} skipped (missing {program.name})")
                continue
            command = [runtime_path, str(program)]
            try:
                data = measure(command, args.runs)
            except (OSError, subprocess.CalledProcessError, RuntimeError) as error:
                print(f"  {runtime:<10} failed: {error}", file=sys.stderr)
                failures += 1
                continue
            output = subprocess.run(command, capture_output=True, text=True)
            actual = output.stdout.strip()
            if actual != expected:
                print(
                    f"  {runtime:<10} output mismatch: expected {expected!r}, got {actual!r}",
                    file=sys.stderr,
                )
                failures += 1
                continue
            data["memory"] = peak_memory_kib(command)
            data["output"] = actual
            case[runtime] = data
            memory_text = f"{data['memory'] / 1024:.1f} MiB" if data["memory"] else "n/a"
            print(
                f"  {runtime:<10} median {format_seconds(data['median'])}"
                f"  min {format_seconds(data['minimum'])}"
                f"  max {format_seconds(data['maximum'])}"
                f"  peak {memory_text}"
            )
        results[case_name] = case

    if failures:
        print()
        print(f"{failures} measurement(s) failed.", file=sys.stderr)

    print()
    print("=" * 78)
    print("INTERPRETERS (baseline: Turtly)")
    print("=" * 78)
    for case_name, case in results.items():
        baseline = case.get("turtly", {}).get("median")
        rows = [
            (name, data)
            for name, data in case.items()
            if name not in JIT_RUNTIMES and data.get("median") is not None
        ]
        if baseline and rows:
            print_table(case_name, rows, baseline)

    print()
    print("=" * 78)
    print("JIT RUNTIMES (reported separately, same baseline)")
    print("=" * 78)
    jit_found = False
    for case_name, case in results.items():
        baseline = case.get("turtly", {}).get("median")
        rows = [
            (name, data)
            for name, data in case.items()
            if name in JIT_RUNTIMES and data.get("median") is not None
        ]
        if baseline and rows:
            jit_found = True
            print_table(case_name, rows, baseline)
    if not jit_found:
        print("No JIT runtime was found.")

    print()
    print("Ratios compare the median of the runtime with the Turtly median.")
    print("A ratio below 1.000x means the runtime was faster than Turtly.")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
