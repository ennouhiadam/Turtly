# The Turtly tutorial

This tutorial teaches Turtly from the beginning. You do not need to know
another programming language, but a little experience with variables and
functions will help.

Turtly is a small language for desktop programs and 2D games. You write `.trtl`
source files, Turtly compiles them to bytecode, and a virtual machine runs the
bytecode. The runtime is written in Rust and uses only the Rust standard
library.

## Install Turtly

You need a stable Rust toolchain. Clone the repository and build a release
binary:

```sh
git clone https://github.com/ennouhiadam/Turtly.git
cd Turtly
cargo build --release
install -m 755 target/release/turtly ~/.local/bin/turtly
```

Make sure `~/.local/bin` is on your `PATH`, then check the version:

```sh
turtly --version
```

On Linux, register `.trtl` files and the Turtly icons for your user:

```sh
turtly install
```

After that, double-clicking a `.trtl` file opens it with Turtly, and the
terminal stays open after the program finishes so you can read its output and
errors. The command writes only to your XDG user directories.

## Install the editor extension

The extension in `editors/vscode/` adds syntax highlighting, snippets, a file
icon theme, and Run and Check commands to VS Code and VSCodium.

```sh
cd editors/vscode
python3 build_vsix.py
code --install-extension dist/turtly-0.1.1.vsix
```

Use `codium --install-extension dist/turtly-0.1.1.vsix` for VSCodium. When
VSCodium is installed from Flatpak, use
`flatpak run com.vscodium.codium --install-extension dist/turtly-0.1.1.vsix`.
The Run command finds Turtly on `PATH` or in common per-user install locations.
Set `turtly.executablePath` if the binary lives somewhere else.

## Your first program

Create a file named `hello.trtl`:

```turtly
output.nl("Hello, Turtly!");
```

Run it:

```sh
turtly run hello.trtl
```

The output is:

```text
Hello, Turtly!
```

`output.nl` writes its values and then a newline. `output` writes without a
newline.

You can compile a file without running it:

```sh
turtly check hello.trtl
```

Turtly reports the instruction count when the file is valid.

## Values and variables

Turtly has text, whole numbers, decimal numbers, booleans, null, paths,
dictionaries, and ranges. Use `let` to create or update a variable:

```turtly
let name = "Amina";
let age = 20;
let height = 1.68;
let ready = true;
let missing = null;

output.nl("Name: " + name);
output.nl("Age: " + age);
output.nl("Height: " + height);
output.nl("Ready: " + ready);
output.nl("Missing: " + missing);
```

A statement normally ends with a semicolon. A newline also ends it, but this
tutorial uses semicolons for consistency.

Variables at the top level are globals. Inside a function, `let` creates a
local variable.

Use `const` for a value that must never change. A constant dictionary is
read-only all the way down:

```turtly
const GREETING = "Hello";
const dict LIMITS = ["retries": 3, "timeout": 10];
output.nl(GREETING);
output.nl(LIMITS["timeout"]);
```

Reassigning a constant, or changing a dictionary that belongs to one, is a
friendly error.

## Numbers

Whole numbers use the `int` type. Decimal numbers use `float`.

```turtly
let whole = 10;
let decimal = 2.5;

output.nl(whole + 3);
output.nl(whole - 3);
output.nl(whole * 3);
output.nl(whole / 4);
output.nl(whole ~/ 4);
output.nl(whole % 4);
output.nl(2 ** 5);
```

Rules to remember:

- `/` always produces a decimal number, so `10 / 4` is `2.5`.
- `~/` is whole division and rounds down, so `-10 ~/ 4` is `-3`.
- `%` takes the sign of the divisor.
- `**` keeps an `int` when the base is whole and the exponent is a
  non-negative whole number.
- An `int` result that does not fit in 64 bits is a friendly error. Use
  `float(...)` for very large values.

Use `round` for whole-number rounding and decimal places:

```turtly
output.nl(round(2.5));
output.nl(round(-2.5));
output.nl(round(52.1396[near:2]));
output.nl(round(-52.1396[cut:2]));
```

`near` rounds to the nearest value with that many decimal places. `cut` drops
digits toward zero and keeps the shortest correct form.

## Text

Text uses single or double quotes. The same quote must close the value:

```turtly
output.nl("double quotes");
output.nl('single quotes');
output.nl("a double \"quote\" inside");
output.nl("a backslash: \\");
```

Text can span several lines:

```turtly
let note = "First line
Second line";
output.nl(note);
```

There are no `\n` or `\t` escape sequences. A backslash escapes only the active
quote and another backslash.

Concatenate text with `+`. A number on either side is converted to text:

```turtly
let name = "Turtly";
output.nl("Hello, " + name + "!");
output.nl("Version " + 1);
```

Text methods return a new value:

```turtly
output.nl("hello world".cap());
output.nl("hello world".caps());
output.nl("hello".up());
output.nl("HELLO".low());
output.nl("banana".count("an"));
output.nl("banana".find("na"));
output.nl("hello world".contains("world"));
output.nl(len("hé✌"));
```

`len` counts Unicode characters, not bytes.

## Conditions

Use `if`, `elif`, and `else`. The colon starts a block, and the block is
indented.

```turtly
let temperature = 21;

if temperature < 10:
    output.nl("Wear a coat.");
elif temperature < 20:
    output.nl("A jacket is enough.");
else:
    output.nl("Light clothes are fine.");
```

Conditions use Turtly's truthiness rules:

- `false`, `null`, zero, empty text, empty paths, and empty dictionaries are
  false;
- everything else is true.

Comparisons return booleans:

```turtly
output.nl(5 == 5);
output.nl(5 != 3);
output.nl(5 > 3);
output.nl(5 <= 3);
output.nl("apple" in "pineapple");
output.nl(3 in [1, 2, 3]);
```

Use `==` for equality. A single `=` is only valid in `let` and named function
arguments.

Combine conditions with `and`, `or`, and `not`. Both `and` and `or` return one
of their operands and short-circuit:

```turtly
let age = 20;
let member = true;

if age >= 18 and member:
    output.nl("Welcome in.");
if age < 13 or not member:
    output.nl("This line does not run.");
```

## Loops

`while` repeats while a condition is true:

```turtly
let number = 0;
while number < 5:
    output(number);
    let number += 1;
output.nl();
```

`break` leaves the nearest loop. `continue` starts the next iteration:

```turtly
let number = 0;
while number < 6:
    let number += 1;
    if number == 3:
        continue;
    if number == 6:
        break;
    output(number);
output.nl();
```

`for` walks a range, dictionary, or text:

```turtly
for i in range(1, 4):
    output(i);
output.nl();

dict fruits = ["apple", "grape", "melon"];
for fruit in fruits:
    output.nl(fruit);

for character in "hé✌":
    output(character);
output.nl();
```

`range(start, stop)` includes `start` and stops before `stop`. Ranges do not
allocate a dictionary.

## Dictionaries

Dictionaries are the only collection type. They use square brackets and can
hold any values:

```turtly
dict fruits = ["apple", "grape", "melon"];
output.nl(fruits);
output.nl(fruits[0]);
output.nl(fruits[-1]);

fruits[1] = "pear";
fruits.add("fig");
fruits.remove(0);

output.nl(fruits);
output.nl(len(fruits));
output.nl(fruits.contains("fig"));
```

Indexes start at 0. Negative indexes count from the end. Reading or writing an
out-of-range index is a friendly error.

Nested dictionaries are allowed:

```turtly
dict person = ["Amina", 30, ["Turtly", "chess"]];
output.nl(person[0]);
output.nl(person[2][1]);
```

Keyed dictionaries use `key: value` pairs. Writing a missing key adds it, and
iterating yields the keys:

```turtly
dict scores = ["alice": 95, "bob": 87];
scores["charlie"] = 92;
scores["alice"] = 100;
output.nl(scores);
output.nl(scores["alice"]);

for name in scores:
    output.nl(name);
```

A literal uses either positional values or key-value pairs, never both. Use
`remove(key)` to delete a keyed entry. Use `add(value)` only with a positional
dictionary.

## Functions

Declare a function with `func` and give a value back with `return`:

```turtly
func greet(name):
    return "Hello, " + name + "!";

output.nl(greet("Turtly"));
```

Parameters may have defaults. Defaults must come after parameters without
defaults:

```turtly
func greet(name, punctuation="!"):
    return "Hello, " + name + punctuation;

output.nl(greet("Turtly"));
output.nl(greet("Turtly", "?"));
output.nl(greet(name="Turtly", punctuation="."));
```

A function without a `return` value, or a bare `return;`, produces `null`.

Functions can call themselves. Turtly stops after 1000 nested calls:

```turtly
func factorial(n):
    if n < 2:
        return 1;
    return n * factorial(n - 1);

output.nl(factorial(6));
```

Functions are declared at the top level and can be called before their
declaration.

To change an existing global from inside a function, declare it with `global`:

```turtly
let score = 1;

func bump():
    global score
    let score += 4;

bump();
output.nl(score);
```

Without `global`, `let score += 4;` inside a function would try to change a
local and produce a friendly error.

## Match

`match` compares a value with one or more cases. Cases do not fall through.
`case _` matches everything and must be last:

```turtly
let command = "start";

match command:
    case "stop":
        output.nl("Stopping.");
    case "start", "restart":
        output.nl("Starting.");
    case _:
        output.nl("Unknown command.");
```

`match` and `case` are soft keywords, so they can still be used as variable
names.

## Paths

A path value keeps a file path in a platform-friendly form. The right side must
be text:

```turtly
path assets = "~\\game\\\\assets\\Logo.ico";
path data = "data/notes/scores.txt";
output.nl(assets);
output.nl(data);
```

Backslashes become forward slashes and repeated slashes collapse. Paths display
like text but are a different type, so a path is not equal to identical text.

## Input

`input` reads one line from the user. The optional argument is the prompt:

```turtly
let name = input("What is your name? ");
output.nl("Hello, " + name + "!");
```

The runtime asks the host for input. An exported app can remove input
permission with `--no-input`; calling `input` then produces a friendly error.

## Handling errors

Turtly errors start with `Oops!` and show the line and source text. You can
protect a block from runtime errors with `suppress`:

```turtly
suppress:
    output.nl(10 / 0);
    output.nl("This still runs.");

output.nl("And so does this.");
```

When a protected statement fails, that statement is skipped and the next
statement in the block continues. Syntax errors are never hidden.

`pass` does nothing and is useful for an empty block. `stop;` ends the whole
program immediately.

## Rounding and random values

Rounding modes work inside `round(...)`:

```turtly
output.nl(round(52.1396[near:2]));
output.nl(round(52.1396[cut:2]));
output.nl(round(-52.1396[cut:2]));
```

`random` picks a character from text, an item from a dictionary, or a number
between two bounds:

```turtly
dict colors = ["red", "green", "blue"];
output.nl(random(colors));
output.nl(random("turtly"));
output.nl(random(1, 6));
```

Both ends of a whole-number range are included. The generator is suitable for
games and examples, not for passwords or security tokens.

## A complete program

This program combines variables, a function, a dictionary, a loop, and rounding:

```turtly
func average(values):
    let total = 0;
    for value in values:
        let total += value;
    return round(total / len(values)[near:1]);

dict scores = [88, 92, 79, 95];
output.nl("Scores: " + scores);
output.nl("Average: " + average(scores));
```

## Start a project

`turtly new` creates a small runnable project:

```sh
turtly new my_app
cd my_app
turtly run main.trtl
```

The folder contains `main.trtl`, `turtly.toml`, and a README. The manifest is
used when you export the program:

```sh
turtly export main.trtl --format app
```

That produces a standalone executable with the source embedded. You can also
export a ZIP, tar.gz, AppImage, deb, rpm, or AUR recipe. See
[documentation.md](documentation.md) for all formats.

## Where to go next

- Read [docs/spec.md](docs/spec.md) for the complete language rules.
- Browse the [examples](examples) folder for runnable programs.
- Read [docs/app_syntax.md](docs/app_syntax.md) for the app layer design.
- Read [bench/results.md](bench/results.md) for measured performance.

When something goes wrong, read the error carefully. Turtly errors are written
to tell you which line failed and what to try next.
