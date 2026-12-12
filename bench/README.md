# Turtly benchmarks

The benchmark suite compares Turtly with Python, Lua, QuickJS, and Node.js on
the same machine. Every runtime executes the same algorithm and prints the same
result. Process startup is included in every timing.

The measured report is in [RESULTS.md](RESULTS.md). This file explains the
method so the numbers can be reproduced and checked.

## Machine

Measurements are taken on the development laptop:

- CPU: Intel Core i5-5300U, 2 cores and 4 threads, 2.30 GHz base, 2.90 GHz
  maximum.
- Memory: 7.6 GiB, no swap.
- Operating system: Linux Mint 22.3, kernel 7.0.0-44-generic, x86_64.
- Rust: rustc 1.100.1 and cargo 1.100.1, stable release build.
- Power: mains.
- CPU governor: `schedutil`.

Record the same details on any machine used for a published run. Do not copy
numbers from another computer.

## Runtimes

| Runtime | Version | Role |
| --- | --- | --- |
| Turtly | 0.1.0, `cargo build --release` | Bytecode VM written in Rust |
| Python | CPython 3.12.3 | Interpreter reference |
| Lua | Lua 5.4.6 | Interpreter reference |
| QuickJS | 2021-03-27 | Interpreter reference |
| Node.js | 18.19.1 | JIT reference, reported separately |

LuaJIT is not installed on this machine. If it is added later, put it in the
JIT table and never mix its results with interpreter results.

## Workloads

| Case | Algorithm | Expected output |
| --- | --- | --- |
| `fibonacci` | Recursive `fib(32)` | `2178309` |
| `loop` | 10,000,000 while-loop iterations adding the counter | `49999995000000` |
| `text` | Append 100,000 single-character pieces to a string | `100000` |
| `collections` | Append 1,000,000 numbers to a list, then sum them | `499999500000` |
| `startup` | Print `Hello, World!` | `Hello, World!` |

Each case uses the same algorithm in every language:

- `bench/fib.trtl`, `fib.py`, `fib.lua`, `fib.js`
- `bench/loop.trtl`, `loop.py`, `loop.lua`, `loop.js`
- `bench/text.trtl`, `text.py`, `text.lua`, `text.js`
- `bench/collections.trtl`, `collections_case.py`, `collections.lua`,
  `collections.js`
- `bench/hello.trtl`, `hello.py`, `hello.lua`, `hello.js`

The suite checks the stdout of every program against the expected value before
accepting a measurement.

## Method

The harness runs each command once as a warm-up, then takes seven measured
runs. The reported number is the median. Minimum and maximum are shown to make
noise visible. Peak memory is the maximum resident set size reported by
`/usr/bin/time -f %M` in a separate run.

Before measuring, the harness prints:

- date and time;
- one-minute load average;
- power source;
- CPU governor;
- measured run count;
- runtime versions.

A load average above 1.0 produces a warning. A busy desktop, a browser, or a
background build can change the numbers, so close unrelated work before a
published run.

## Commands

From the repository root:

```sh
cargo build --release
python3 bench/run.py
```

Useful options:

```sh
python3 bench/run.py --runs 9
python3 bench/run.py --turtly /usr/local/bin/turtly
```

The script uses only the Python standard library and is not part of the Turtly
runtime.

## Reporting rules

- One table per case with median, minimum, maximum, ratio to Turtly, and peak
  memory.
- A ratio above `1.000x` means the runtime was slower than Turtly. A ratio below
  `1.000x` means it was faster.
- JIT runtimes belong in their own table. Do not average JIT results into
  interpreter results.
- State any warning, skipped runtime, or unusual condition next to the run.
- Keep the exact date, runtime versions, and commands with the results.
