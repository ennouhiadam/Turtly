# Benchmark results

Measured on 2026-12-11 at 15:42:11 on the development laptop. The harness ran
one warm-up and seven measured repetitions per case. Process startup is
included in every timing, and the reported value is the median.

[README.md](README.md) explains the workloads, commands, and reporting rules.

## Machine and software

- CPU: Intel Core i5-5300U, 2 cores and 4 threads, 2.30 GHz base, 2.90 GHz
  maximum.
- Memory: 7.6 GiB, no swap.
- Operating system: Linux Mint 22.3, kernel 7.0.0-44-generic, x86_64.
- Power source: mains.
- CPU governor: `schedutil`.
- Rust: rustc 1.100.1 and cargo 1.100.1.
- Turtly: 0.1.0, release build from `cargo build --release`.
- Python: CPython 3.12.3.
- Lua: Lua 5.4.6.
- QuickJS: 2021-03-27.
- Node.js: 18.19.1, JIT, reported separately.

## Conditions

The one-minute load average at the start was **0.66**, below the harness warning
threshold of 1.0, and the machine was otherwise idle. The minimum and maximum
columns show the spread of the seven samples. Most samples stayed close to the
median; a few maxima reached about fifteen percent above it.

Exact commands:

```sh
cargo build --release
python3 bench/run.py
```

Peak memory was measured in a separate run with `/usr/bin/time -f %M`, which
reports maximum resident set size in KiB.

## Interpreters

Ratios compare the runtime median with the Turtly median. A ratio above
`1.000x` means the runtime was slower than Turtly; a ratio below `1.000x` means
it was faster.

### Fibonacci: recursive `fib(32)`

| Runtime | Median | Minimum | Maximum | Ratio to Turtly | Peak RSS |
| --- | ---: | ---: | ---: | ---: | ---: |
| Turtly | 0.2450 s | 0.2436 s | 0.2597 s | 1.000x | 3.1 MiB |
| Python 3.12.3 | 0.4443 s | 0.4293 s | 0.4686 s | 1.813x slower | 9.3 MiB |
| Lua 5.4.6 | 0.2533 s | 0.2338 s | 0.3022 s | 1.034x slower | 2.5 MiB |
| QuickJS | 0.3809 s | 0.3720 s | 0.4053 s | 1.555x slower | 2.8 MiB |

### Loop: 10,000,000 while-loop iterations

| Runtime | Median | Minimum | Maximum | Ratio to Turtly | Peak RSS |
| --- | ---: | ---: | ---: | ---: | ---: |
| Turtly | 0.2567 s | 0.2555 s | 0.2954 s | 1.000x | 3.0 MiB |
| Python 3.12.3 | 1.6958 s | 1.6787 s | 1.7517 s | 6.606x slower | 9.3 MiB |
| Lua 5.4.6 | 0.5032 s | 0.4847 s | 0.5836 s | 1.960x slower | 2.5 MiB |
| QuickJS | 0.7484 s | 0.7285 s | 0.8241 s | 2.915x slower | 2.8 MiB |

### Text: append 100,000 single-character pieces

| Runtime | Median | Minimum | Maximum | Ratio to Turtly | Peak RSS |
| --- | ---: | ---: | ---: | ---: | ---: |
| Turtly | 1.2955 s | 1.2805 s | 1.3086 s | 1.000x | 3.8 MiB |
| Python 3.12.3 | 0.3301 s | 0.3246 s | 0.3506 s | 3.924x faster | 9.5 MiB |
| Lua 5.4.6 | 0.6304 s | 0.6179 s | 0.6446 s | 2.055x faster | 3.3 MiB |
| QuickJS | 0.3011 s | 0.2993 s | 0.3147 s | 4.302x faster | 3.1 MiB |

### Collections: append 1,000,000 numbers, then sum them

| Runtime | Median | Minimum | Maximum | Ratio to Turtly | Peak RSS |
| --- | ---: | ---: | ---: | ---: | ---: |
| Turtly | 0.1819 s | 0.1805 s | 0.2069 s | 1.000x | 26.0 MiB |
| Python 3.12.3 | 0.1792 s | 0.1677 s | 0.1953 s | 1.015x faster | 47.5 MiB |
| Lua 5.4.6 | 0.1332 s | 0.1289 s | 0.1511 s | 1.366x faster | 18.5 MiB |
| QuickJS | 0.1951 s | 0.1925 s | 0.2135 s | 1.073x slower | 17.9 MiB |

### Startup: print one line

| Runtime | Median | Minimum | Maximum | Ratio to Turtly | Peak RSS |
| --- | ---: | ---: | ---: | ---: | ---: |
| Turtly | 0.0014 s | 0.0014 s | 0.0016 s | 1.000x | 3.0 MiB |
| Python 3.12.3 | 0.0170 s | 0.0154 s | 0.0226 s | 11.790x slower | 9.3 MiB |
| Lua 5.4.6 | 0.0014 s | 0.0013 s | 0.0015 s | 0.983x faster | 2.2 MiB |
| QuickJS | 0.0015 s | 0.0015 s | 0.0016 s | 1.040x slower | 2.7 MiB |

## JIT runtime

Node.js compiles hot JavaScript to machine code at run time. Its results are
kept out of the interpreter tables and are never averaged with them.

| Case | Node.js median | Minimum | Maximum | Ratio to Turtly | Peak RSS |
| --- | ---: | ---: | ---: | ---: | ---: |
| Fibonacci | 0.1754 s | 0.1737 s | 0.2081 s | 1.397x faster | 50.1 MiB |
| Loop | 0.1496 s | 0.1491 s | 0.1825 s | 1.716x faster | 49.8 MiB |
| Text | 0.1549 s | 0.1475 s | 0.1878 s | 8.363x faster | 53.7 MiB |
| Collections | 0.2210 s | 0.2180 s | 0.2484 s | 1.215x slower | 101.1 MiB |
| Startup | 0.1396 s | 0.1335 s | 0.1604 s | 96.617x slower | 46.6 MiB |

## What the numbers show

Turtly is the fastest interpreter on recursion and loops in this run, and its
startup time is a near-tie with Lua:

- `fib(32)`: Turtly is 1.03x faster than Lua, 1.56x faster than QuickJS, and
  1.81x faster than CPython. Node.js is 1.40x faster than Turtly.
- The 10,000,000-iteration loop: Turtly is 1.96x faster than Lua, 2.92x faster
  than QuickJS, and 6.61x faster than CPython. Node.js is 1.72x faster than
  Turtly.
- Startup: Turtly is 1.04x faster than QuickJS and 11.79x faster than CPython.
  Lua and Turtly are effectively tied at 0.0014 s; Node.js pays a 96.6x startup
  cost.

The clear loss is repeated text concatenation. Turtly text is immutable, so
`text = text + "x"` copies the growing value. At 100,000 pieces, CPython is
3.92x faster, Lua is 2.06x faster, QuickJS is 4.30x faster, and Node.js is
8.36x faster. The suite uses 100,000 pieces rather than 1,000,000 so the text
case finishes in reasonable time while still showing the cost.

Collections are close among the interpreters. Lua is 1.37x faster and CPython
is 1.02x faster, while QuickJS is 1.07x slower. Node.js is 1.22x slower than
Turtly. Turtly uses more memory for this case than Lua or QuickJS because every
dictionary item is a full runtime value and the dictionary grows to one million
entries.

Turtly wins over Node.js on collections and startup, and Node.js wins recursion,
the loop, and repeated text. Node.js also uses 46.6 to 101.1 MiB, while Turtly
stays between 3.0 and 26.0 MiB.

These results describe one laptop on one day. Re-run the suite on your own
machine before drawing conclusions about a different CPU, operating system, or
runtime version.
