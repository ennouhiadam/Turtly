# The Turtly tutorial

This tutorial teaches Turtly 26.51 from an empty folder to a packaged
application. It assumes no previous programming language, but it does not hide
the ideas that make larger programs work: scope, functions, references,
constants, errors, and packaging.

Each numbered chapter is designed as one YouTube lesson. Type the examples,
run them, and do the short exercise at the end before moving on. Every
`turtly` block in this file is compiled, executed, and checked for output by
the repository test suite, so the code you see is real code that runs.

The complete language rules live in [docs/spec.md](docs/spec.md). The command
line, project, API, and packaging reference lives in
[documentation.md](documentation.md).

## Contents

1. [What Turtly is and how it runs](#1-what-turtly-is-and-how-it-runs)
2. [Install and set up](#2-install-and-set-up)
3. [Your first program](#3-your-first-program)
4. [The shape of a program](#4-the-shape-of-a-program)
5. [Values, variables, and truthiness](#5-values-variables-and-truthiness)
6. [Text](#6-text)
7. [Numbers](#7-numbers)
8. [Booleans, null, and logic](#8-booleans-null-and-logic)
9. [Paths](#9-paths)
10. [Dictionaries](#10-dictionaries)
11. [Ranges](#11-ranges)
12. [Constants](#12-constants)
13. [Conditions and loops](#13-conditions-and-loops)
14. [Functions](#14-functions)
15. [Match](#15-match)
16. [Input, output, and suppression](#16-input-output-and-suppression)
17. [Errors, limits, and debugging](#17-errors-limits-and-debugging)
18. [Projects](#18-projects)
19. [The command line](#19-the-command-line)
20. [Packaging and sharing apps](#20-packaging-and-sharing-apps)
21. [The editor workflow](#21-the-editor-workflow)
22. [Embedding Turtly in Rust](#22-embedding-turtly-in-rust)
23. [Testing, benchmarks, and the repository](#23-testing-benchmarks-and-the-repository)
24. [A complete project and next steps](#24-a-complete-project-and-next-steps)
25. [Quick reference](#25-quick-reference)

## 1. What Turtly is and how it runs

Turtly is a programming language for small desktop programs and 2D games. You
write a `.trtl` source file, Turtly compiles it to bytecode, and a virtual
machine runs the bytecode. The compiler and virtual machine are written in Rust
with only the Rust standard library.

The journey of a program is:

1. The **lexer** turns UTF-8 source into tokens and handles indentation.
2. The **parser** builds a syntax tree and reports syntax errors with a line.
3. The **compiler** checks names and types that can be checked early, then
   produces bytecode.
4. The **virtual machine** executes the bytecode on a value stack.
5. The **host** provides output and input. The VM itself never touches the
   terminal, so tests, editors, and future desktop front ends can supply their
   own host.

This separation is why Turtly can give friendly errors, count instructions with
`turtly check`, and embed a program inside a copy of the runtime.

Version 26.51 includes the language, the command line, desktop integration on
Linux, the editor extension, and the packaging tools. The visual app builder
described in [docs/app_syntax.md](docs/app_syntax.md) is a design preview for a
later release. Everything this tutorial teaches is part of 26.51.

Here is the smallest useful Turtly program:

```turtly
output.nl("Turtly is running.");
```

`output.nl` writes its values and then a newline. You will meet the rest of the
built-ins in chapter 16.

**Exercise.** Run the program above with `turtly run`. Change the message and
run it again.

## 2. Install and set up

The canonical installation instructions are the **Install** section of
[readme.md](readme.md#install). Follow it first if `turtly` is not on your
`PATH`. This chapter covers verification and the editor, not a second copy of
the same steps.

Check the version:

```sh
turtly --version
```

The output is:

```text
turtly 26.51
```

On Linux, register the `.trtl` file type, the Turtly icons, and the terminal
launcher for your user:

```sh
turtly install
```

This writes only to your XDG user directories. Double-clicking a `.trtl` file
opens the Turtly launcher, and the terminal stays open after the program ends so
you can read output and errors.

Build and install the VS Code or VSCodium extension:

```sh
cd editors/vscode
python3 build_vsix.py
code --install-extension dist/turtly-0.1.4.vsix
```

For VSCodium, replace `code` with `codium`. For Flatpak VSCodium:

```sh
flatpak run com.vscodium.codium --install-extension dist/turtly-0.1.4.vsix
```

The extension is also listed on
[Open VSX](https://open-vsx.org/extension/ennouhiadam/turtly); search for Turtly
in VSCodium's Extensions view.

The extension searches `PATH` and common per-user install locations. If your
binary is elsewhere, set `turtly.executablePath` in the extension settings.

Create a practice project:

```sh
mkdir learn-turtly
cd learn-turtly
turtly new hello
cd hello
turtly run main.trtl
```

The output is `Hello from Hello!`.

If the shell says `turtly: command not found`, add the folder that contains the
binary to `PATH`. If double-clicking still opens a text editor, run
`turtly install` again after moving the binary.

**Exercise.** Open the project folder in your editor, find the Run and Check
commands, and run `main.trtl` from the editor.

## 3. Your first program

Create `hello.trtl`:

```turtly
let greeting = "Hello";
let audience = "world";
output.nl(greeting + ", " + audience + "!");
```

Run it:

```sh
turtly run hello.trtl
```

Output:

```text
Hello, world!
```

`output` writes its values without a newline. `output.nl` adds one newline at
the end. Adjacent values are separated by a single space:

```turtly
output("one", 2, true);
output.nl();
output.nl("three");
```

Output:

```text
one 2 true
three
```

A single text value is written exactly as written, including newlines inside
the text. With no values, `output()` writes nothing and `output.nl()` writes one
newline.

Compile without running:

```sh
turtly check hello.trtl
```

`check` catches lexer, parser, and compile errors. It does not execute the
program, so a runtime error such as division by zero is not caught by `check`.
It reports the instruction count of a valid program.

The command line uses three exit codes:

- `0` means success.
- `1` means a Turtly compile or runtime error.
- `2` means a command-line usage error.

**Exercise.** Print three lines with one `output.nl` call and two `output`
calls. Then break a quote on purpose and read the error.

## 4. The shape of a program

A statement normally ends with a semicolon or a newline. Both forms work:

```turtly
let a = 1;
let b = 2
output.nl(a + b)
```

Output: `3`.

A semicolon can separate several statements on one line:

```turtly
let a = 1; let b = 2; output.nl(a + b)
```

Blocks use indentation. A colon introduces a block, and the indented lines
below it belong to that block:

```turtly
if true:
    output.nl("inside the block");
    output.nl("still inside");
output.nl("outside");
```

A tab counts as four spaces. Use spaces consistently. A dedent must return to a
width that was used earlier in the file.

Code inside unclosed brackets may span lines:

```turtly
dict numbers = [
    1,
    2,
];
output.nl(
    len(numbers),
    numbers[2]
);
```

Output: `2 2`.

The first non-empty line must not be indented. Blank lines do not affect
indentation. Turtly accepts LF, CRLF, and lone CR line endings and strips an
optional UTF-8 byte-order mark. A shebang line is not special.

### Comments

Turtly comments open with `//` and close with `//`. Both markers are required.
A comment may span lines. Comment text is replaced with spaces before parsing,
so line numbers stay correct.

```text
output.nl("visible"); // this part is hidden //
// this comment starts here
and continues on this line
and closes at the end of this line //
output.nl("visible again");
```

`//` inside quoted text is ordinary text, not a comment. Comments do not nest:
the first closing `//` ends the comment. An opening marker without a closing
marker is a lexer error:

```text
Oops! Line 1: This comment never closes. Add the closing `//` or keep the comment on one line.
```

The repository's own files do not use comments, but your programs may.

### One-line compound statements

A line may contain simple statements followed by **one** compound statement as
the last item. The body is the rest of the line:

```turtly
let x = 2; if x == 2: output.nl("two")
```

Output: `two`.

A one-line body may contain simple statements separated by semicolons:

```turtly
let x = 1; if x == 1: output("a"); output.nl("b")
```

Output: `ab`.

A one-line body may not contain a second compound statement. `elif` and `else`
need their own lines. `match` needs its indented `case` lines.

### Names and keywords

Names start with a Unicode letter or underscore and continue with letters,
digits, or underscores.

Hard keywords cannot be used as names: `let`, `path`, `dict`, `const`, `if`,
`elif`, `else`, `while`, `for`, `in`, `func`, `return`, `break`, `continue`,
`pass`, `stop`, `suppress`, `and`, `or`, `not`, `global`, and `null`.

`true` and `false` are reserved and accepted in any letter case. `match` and
`case` are soft keywords: they keep their special meaning at the start of a
statement, but they can still be variable names.

```turtly
let match = 2;
let case = 3;
output.nl(match + case);
```

Output: `5`.

These words are reserved for future features and cannot start a line yet:
`class`, `id`, `page`, `window`, `icon`, `set`, `enable`, `disable`, `tab`,
`name`, `button`, `dropdown`, `image`, `upload`, `video`, and `yield`. Most can
still be used inside expressions or after `let`.

Built-in function names cannot be used for user functions. Turtly always spells
the colour concept `color`; writing `colour` produces a friendly error.

**Exercise.** Rewrite the three-line hello program as three statements on one
line, then as a one-line `if`.

## 5. Values, variables, and truthiness

Turtly has these value types:

- `null`, the deliberate empty value;
- booleans: `true` and `false`;
- `int`, a signed 64-bit whole number;
- `float`, an IEEE-754 double;
- text;
- paths;
- dictionaries;
- ranges.

Use `let` to create or update a variable:

```turtly
let name = "Amina";
let age = 20;
let height = 1.68;
let ready = true;
let missing = null;
output.nl(name, age, height, ready, missing);
```

Output: `Amina 20 1.68 true null`.

`dict` and `path` are declaration forms with their own checking:

```turtly
dict scores = ["Amina": 20, "Turtly": 10];
path assets = "/opt/turtly/assets";
output.nl(scores["Amina"], assets);
```

The `dict` and `path` keywords choose how the value is created. They are not
permanent types: a later `let` can bind a new value of any type to the same
name. Prefer re-declaring with `dict` or `path` when you want another value of
the same kind.

Shortcut assignments update an existing variable:

```turtly
let score = 10;
let score += 5;
let score -= 2;
let score *= 3;
let score /= 2;
output.nl(score);
```

Output: `19.5`. `/=` always produces a decimal number.

A bare `=` does not change a variable. Use `let`. A single `=` is only valid in
a declaration or a named argument; in a condition it asks for `==`.

### Truthiness

Conditions use these rules:

- `null` is false.
- `false` is false.
- zero is false.
- empty text, an empty path, an empty dictionary, and an empty range are false.
- everything else is true.

```turtly
output.nl(bool(""), bool("false"), bool(0), bool(0.0));
output.nl(bool([]), bool(range(2, 1)), bool("0"));
```

Output:

```text
false true false false
false false true
```

Notice that `bool("false")` is true: the text is not empty. Only empty text is
false. Use `== "false"` when you mean the word.

**Exercise.** Predict the truthiness of `[]`, `[0]`, `""`, `" "`, and
`range(1, 0)`, then check with `bool`.

## 6. Text

Text uses single or double quotes. The same quote must close the value:

```turtly
output.nl("double quotes");
output.nl('single quotes');
output.nl("it's fine inside double quotes");
output.nl('say "hello" inside single quotes');
```

Output:

```text
double quotes
single quotes
it's fine inside double quotes
say "hello" inside single quotes
```

A backslash escapes the active quote and a backslash. Other backslashes are
kept as written, so there are no `\n` or `\t` escape sequences:

```turtly
output.nl("He said \"hello\".");
output.nl("a backslash: \\");
output.nl("a literal backslash-n: \n");
```

Output:

```text
He said "hello".
a backslash: \
a literal backslash-n: \n
```

Text may contain real newlines:

```turtly
output.nl("line one
line two");
```

Text is stored as UTF-8. `len` and iteration count Unicode characters, not
bytes:

```turtly
let mixed = "hé✌";
output.nl(len(mixed));
for ch in mixed:
    output(ch, "|");
output.nl();
```

Output:

```text
3
h |é |✌ |
```

Text does not support indexing or slicing with `[...]`. Use `for` to read
characters and `find` to locate a character position.

### Text methods

| Method | Result |
| --- | --- |
| `len()` | Number of Unicode characters |
| `contains(piece)` | True when the piece appears |
| `cap()` | First character uppercase, the rest lowercase |
| `caps()` | First letter of each word uppercase |
| `up()` | All characters uppercase |
| `low()` | All characters lowercase |
| `count(piece)` | Number of non-overlapping matches |
| `find(piece)` | 1-based character position of the first match, or `-1` |

Methods return new text; they never change the original:

```turtly
let phrase = "hello world";
output.nl(phrase.cap());
output.nl(phrase.caps());
output.nl(phrase.up());
output.nl("BANANA".low().count("an"));
output.nl("banana".find("na"));
output.nl(phrase.contains("world"));
```

Output:

```text
Hello world
Hello World
HELLO WORLD
2
3
true
```

`find` returns a character position, not a byte offset, and `-1` when the piece
is absent. `count("")` has the same shape as Python: it returns the number of
gaps, which is `len(text) + 1`.

`+` joins text. If either side is not text, Turtly uses its displayed form:

```turtly
output.nl("Score: " + 42);
output.nl("Ready: " + true);
output.nl("Missing: " + null);
output.nl("ab" * 3);
output.nl(2 * "cd");
```

Output:

```text
Score: 42
Ready: true
Missing: null
ababab
cdcd
```

Text repetition requires a whole, non-negative count and may not exceed 64 MiB.
Text comparisons use character order: `"A" < "a"` is true.

`in` and `not in` test whether a piece of text appears:

```turtly
output.nl("ell" in "hello", "z" not in "hello");
```

Output: `true true`.

**Exercise.** Print your name in title case, count the letter `a` in a sentence,
and print the position of the first space.

## 7. Numbers

`int` is a signed 64-bit whole number. `float` is a double-precision decimal
number. A literal with a decimal point or exponent is a float; everything else
is an int. A leading sign is a unary operator, not part of the literal.

```turtly
output.nl(7, 7.0, 2 ** 10, 7 / 2);
```

Output: `7 7 1024 3.5`. Whole floats display without a decimal part.

Arithmetic rules:

- `+`, `-`, and `*` return an `int` when both sides are ints.
- If either side is a float, the answer is a float.
- `/` always returns a float, even for two ints.
- `~/` is floor division, rounding toward negative infinity.
- `%` uses the sign of the divisor.
- `**` returns an int when the base is an int and the exponent is a
  non-negative int; otherwise it returns a float or a friendly error.
- Integer overflow is a friendly error that suggests `float(...)`.

```turtly
output.nl(7 / 2);
output.nl(7.0 ~/ 2);
output.nl(-7 ~/ 2);
output.nl(-7 % 3);
output.nl(7 % -3);
```

Output:

```text
3.5
3
-4
2
-2
```

`/` rejects division by zero. `%` also rejects a zero divisor. Arithmetic
results must be finite.

### Precedence and associativity

From lowest to highest:

| Level | Operators |
| --- | --- |
| 1 | `or` |
| 2 | `and` |
| 3 | `not` |
| 4 | `==` `!=` `<` `<=` `>` `>=` `in` `not in` |
| 5 | `+` `-` |
| 6 | `*` `/` `~/` `%` |
| 7 | unary `+` `-` |
| 8 | `**` |
| 9 | calls, methods, indexing |

`**` is right associative and binds before unary minus. Comparisons do not
chain.

```turtly
output.nl(-2 ** 2);
output.nl((-2) ** 2);
output.nl(2 ** 3 ** 2);
output.nl(not 1 == 2);
```

Output:

```text
-4
4
512
true
```

`not` binds weaker than a comparison, so `not 1 == 2` means
`not (1 == 2)`.

A chained comparison is a friendly error:

```text
Oops! Line 1: Turtly doesn't allow chained comparisons like `a < b < c`. Write `a < b and b < c` instead.
```

### Casts and number functions

| Call | Result |
| --- | --- |
| `int(value)` | Whole number, truncating toward zero |
| `float(value)` or `flt(value)` | Decimal number |
| `str(value)` | Displayed form as text |
| `abs(n)` | Absolute value, keeping the number type |
| `floor(n)` | Largest whole number at or below `n`, as an int |
| `ceil(n)` | Smallest whole number at or above `n`, as an int |
| `sqrt(n)` | Square root as a float; rejects negative input |
| `min(a, b)` | Smaller of two numbers |
| `max(a, b)` | Larger of two numbers |

```turtly
output.nl(int(3.9), int(-3.9), int("42"));
output.nl(float("2.5"), flt("1e2"));
output.nl(abs(-3), abs(-3.5));
output.nl(floor(3.9), ceil(3.1), floor(-3.1), ceil(-3.9));
output.nl(sqrt(9), sqrt(2));
output.nl(min(3, 3.5), max(3, 3.5));
```

Output:

```text
3 -3 42
2.5 100
3 3.5
3 4 -4 -3
3 1.4142135623730951
3 3.5
```

`int("3.7")` is an error that suggests `float("3.7")`; it does not silently
truncate text. `int(true)` is an error because booleans are not numbers.
`min` and `max` accept numbers only.

### Rounding

`round(n)` returns the nearest whole number as an int. Exact halves round away
from zero.

A decimal mode uses `[near:n]` or `[cut:n]` inside the parentheses:

- `near` rounds to `n` decimal places, nearest.
- `cut` drops digits after `n` decimal places, toward zero, and keeps the
  shortest correct form.

```turtly
output.nl(round(2.5), round(-2.5), round(2.4), round(2.6));
output.nl(round(52.1396[near:2]));
output.nl(round(52.1396[cut:2]));
output.nl(round(-52.1396[cut:2]));
output.nl(round(0.29[cut:2]));
output.nl(round(2.00[cut:2]));
```

Output:

```text
3 -3 2 3
52.14
52.13
-52.13
0.29
2
```

The precision must be a whole number from 0 to 1000. `near` and `cut` are only
valid in this position inside `round(...)`.

**Exercise.** Compute the average of 7, 8, and 10. Print it with two decimal
places using `near`, then truncate the same answer with `cut`.

## 8. Booleans, null, and logic

Booleans are `true` and `false`, accepted in any letter case. `null` is the
deliberate empty value and is written in lowercase.

`and`, `or`, and `not` work with truthiness:

- `and` returns the first false operand, or the last operand when all are true.
- `or` returns the first true operand, or the last operand when all are false.
- Both short-circuit: the right side is not evaluated when the result is
  already known.

```turtly
output.nl(0 or "fallback");
output.nl("first" and "second");
output.nl(null and 1);
output.nl(null or 1);
output.nl(false or null);
output.nl(not 0, not "");
```

Output:

```text
fallback
second
null
1
null
true true
```

Because operands are returned, `and` and `or` are not restricted to booleans.

Use `==` for equality and `!=` for inequality. `==` compares numbers by numeric
value across int and float; dictionaries compare deeply; keyed dictionaries
compare by key-value pairs regardless of order. Different types are unequal.

```turtly
output.nl(3 == 3.0, "3" == 3, null == false);
output.nl([1, 2] == [1, 2]);
output.nl(["a": 1, "b": 2] == ["b": 2, "a": 1]);
```

Output:

```text
true false false
true
true
```

Ordering comparisons work only between two numbers, two text values, or two
paths. Comparing a boolean with a boolean using `<` is an error, and chained
comparisons are not allowed.

**Exercise.** Write a condition that is true when a variable is not null and is
greater than zero, using `and`.

## 9. Paths

A path starts as text and is normalised for display and comparison:

```turtly
path assets = "~\\game\\\\assets\\Logo.ico";
path clean = "/opt" + "/" + "/turtly/./bin";
output.nl(assets);
output.nl(clean);
output.nl(len(clean));
```

Output:

```text
~/game/assets/Logo.ico
/opt/turtly/./bin
17
```

Normalisation turns backslashes into forward slashes, collapses repeated
slashes, and keeps a dot component as written. Paths display like text but are a
different type: a path does not equal the same text.

```turtly
path p = "a" + "/" + "/" + "b";
path q = "a/b";
path r = "b";
output.nl(p == q);
output.nl(p == "a/b");
output.nl(p < r);
output.nl(p + "/file");
```

Output:

```text
true
false
true
a/b/file
```

`+` with a path produces text. Paths support `len()`, ordering, and file
methods. They do not support `contains`, `find`, or indexing. To loop over a
path, convert it with `str(path)` first.

A `path` declaration requires text on the right side:

```text
Oops! Line 1: A path must start from text, for example path p = "assets/logo.png"; not a whole number.
```

A path can be read-only with `const path`:

```turtly
const path CONFIG = "~/turtly/config.txt";
output.nl(CONFIG);
```

Path methods work on real files and folders. A relative path starts from the
program's working directory, and `~` means your home folder. These methods need
the `filesystem` permission when the program is exported.

```text
path folder = "~/turtly-notes";
folder.file.create("today.txt", "hello");
output.nl(folder.list());
path note = folder + "/today.txt";
output.nl(note.read());
note.write("updated");
folder.file.trash("today.txt");
```

`folder.file.create("today.txt", "hello")` creates the file inside the folder.
The folder must already exist, and the name cannot contain a slash or backslash.
`folder.list()` returns a sorted positional dictionary of names in the folder.
`note.write(...)` creates or replaces a file. `note.read()` returns UTF-8 text up
to 64 MiB. `folder.file.trash("today.txt")` moves the file to the system trash
on Linux and macOS, or to `%LOCALAPPDATA%\Turtly\Trash` on Windows. A folder
path passed to `read()` or `write()` is a friendly error, and a
file path passed to `list()` or `file.create(...)` is too.

**Exercise.** Store a folder path with repeated slashes, print its normalised
form, and print the length of the normalised path. Then create a file in an
existing folder, read it, and move it to the trash.

## 10. Dictionaries

Dictionaries are the only collection type. A positional dictionary lists
values. A keyed dictionary pairs each key with a value using `key: value`.
A literal must use one shape or the other, never both.

```turtly
dict fruits = ["apple", "grape", 50 + " Calories", null];
dict scores = ["alice": 95, "bob": 87];
dict nested = [1, ["two", 3], true];
output.nl(fruits);
output.nl(scores);
output.nl(nested);
```

Output:

```text
[apple, grape, 50 Calories, null]
[alice: 95, bob: 87]
[1, [two, 3], true]
```

The `dict` keyword declares the name. After that, use the name by itself:
`fruits`, `fruits[1]`, `fruits.add("pear")`. The old dotted form `dict.fruits`
is not valid.

### Positional dictionaries

Indexes start at 1. Negative indexes count from the end. Reading or writing an
out-of-range position is a friendly error. Indexes must be whole numbers.

```turtly
dict fruits = ["apple", "grape"];
fruits[1] = "melon";
fruits.add("pear");
fruits.remove(-1);
output.nl(fruits);
output.nl(fruits[1], fruits[-1], fruits.len());
```

Output:

```text
[melon, grape]
melon grape 2
```

`add(value)` appends one value and works only on positional dictionaries.
`remove(position)` removes a positional entry. Both change the dictionary in
place and return `null`.

### Keyed dictionaries

Keys may be any value. Reading a missing key and removing a missing key are
friendly errors. Writing a missing key inserts a new entry at the end.

```turtly
dict scores = ["alice": 95, "bob": 87];
scores["charlie"] = 92;
scores["alice"] = 100;
output.nl(scores);
output.nl(scores["alice"], scores["charlie"]);
output.nl("bob" in scores);
output.nl(scores.contains("bob"));
```

Output:

```text
[alice: 100, bob: 87, charlie: 92]
100 92
true
true
```

Keyed dictionaries do not support `add`. Use `scores[key] = value;` instead.
`remove(key)` removes a keyed entry.

A key may be a number, text, boolean, null, path, or another value. Numeric keys
compare by numeric value, so a key written as `1` is found by `1.0`:

```turtly
dict lookup = [1: "one", 2.0: "two", true: "yes"];
output.nl(lookup[1.0], lookup[2], lookup[true]);
```

Output: `one two yes`.

### Iteration, equality, and aliases

Iterating a positional dictionary yields its values. Iterating a keyed
dictionary yields its keys.

```turtly
dict fruits = ["apple", "grape"];
for fruit in fruits:
    output(fruit);
    output("|");
output.nl();

dict scores = ["alice": 95, "bob": 87];
for name in scores:
    output(name);
    output("|");
output.nl();
```

Output:

```text
apple|grape|
alice|bob|
```

Two keyed dictionaries are equal when they contain the same pairs, even when
the insertion order differs. Positional dictionaries compare by position.

Dictionaries are reference values. Two names can refer to the same dictionary,
and a change through one name is visible through the other:

```turtly
dict original = [1, 2];
let alias = original;
alias.add(3);
output.nl(original);
output.nl(alias);
```

Output:

```text
[1, 2, 3]
[1, 2, 3]
```

Passing a dictionary to a function passes the same reference. Rebinding the
parameter inside the function does not change the caller's variable:

```turtly
func change(items):
    items.add(3);
func rebind(items):
    let items = [9];
    return items;
dict numbers = [1, 2];
change(numbers);
output.nl(numbers);
output.nl(rebind(numbers), numbers);
```

Output:

```text
[1, 2, 3]
[9] [1, 2, 3]
```

### Dictionary methods

| Method | Works on | Result |
| --- | --- | --- |
| `len()` | any dictionary | Number of entries |
| `contains(item)` | any dictionary | Value present, or key present |
| `count(item)` | any dictionary | Number of matching values or keys |
| `find(item)` | any dictionary | 1-based first position or key position, or `-1` |
| `add(item)` | positional dictionary | Appends one value |
| `remove(item)` | any dictionary | Removes one position or one key |

`len(x)` and `x.len()` are the same. A dictionary may hold at most 10,000,000
items.

**Exercise.** Build a positional list of three favourite foods, replace the
middle one, append a fourth, remove the first, and print the result. Then build
a keyed dictionary that maps each food to a rating.

## 11. Ranges

`range(start, stop)` counts from `start` through `stop`, including both
bounds. Ranges do not allocate a dictionary.

```turtly
for n in range(1, 5):
    output.nl(n);
output.nl(range(2, 5));
output.nl(len(range(2, 5)));
output.nl(range(2, 5) == range(2, 5));
```

Output:

```text
1
2
3
4
5
range(2, 5)
4
true
```

A `stop` smaller than `start` produces an empty range:

```turtly
for n in range(3, 1):
    output("never");
output.nl(bool(range(3, 1)), len(range(3, 1)));
```

Output: `false 0`.

Both arguments must be whole numbers. Ranges support `len()`, iteration,
equality, and display. They do not support indexing, `contains`, or `in`; use a
comparison in a loop when you need membership:

```turtly
let found = false;
for n in range(2, 7):
    if n == 5:
        let found = true;
output.nl(found);
```

Output: `true`.

**Exercise.** Print every even number from 10 down to 2 using a range and a
condition. Print the length of the range.

## 12. Constants

`const` declares a read-only binding. The right side may be any expression:

```turtly
const PI = 3.14159;
const GREETING = "Hello";
output.nl(PI, GREETING);
```

Output: `3.14159 Hello`.

A constant cannot be reassigned with `let`, a shortcut assignment, or another
`const` declaration. A local or parameter may not hide a top-level constant.

`const dict name = [...]` requires a `[ ]` literal. Every dictionary reachable
from a constant is deeply read-only, including through nested items and other
names that refer to the same dictionary:

```turtly
const dict CONFIG = ["debug": true, "retries": 3];
output.nl(CONFIG["debug"], CONFIG["retries"]);
```

Output: `true 3`.

Changing a constant dictionary is a runtime error:

```text
Oops! Line 3: This dictionary belongs to a constant, so it can't be changed.
```

The same protection applies when a nested dictionary escapes through another
name:

```text
Oops! Line 3: This dictionary belongs to a constant, so it can't be changed.
```

A plain `const` may hold a dictionary created elsewhere, and it freezes that
dictionary too. A constant inside a function is local to that function.

**Exercise.** Declare a constant dictionary of three settings, print one
setting, and then try to change it in a scratch copy to see the error.

## 13. Conditions and loops

### if, elif, else

```turtly
let temperature = 18;
if temperature >= 25:
    output.nl("hot");
elif temperature >= 15:
    output.nl("mild");
else:
    output.nl("cold");
```

Output: `mild`.

Conditions use truthiness. Every branch has its own indented block. A single
`=` in a condition is an error that asks for `==`.

### while

```turtly
let n = 1;
while n <= 3:
    output(n, " ");
    let n += 1;
output.nl();
```

Output: `1 2 3`.

`break` leaves the nearest loop. `continue` starts the next iteration. Both are
compile errors outside a loop.

```turtly
let n = 0;
while n < 10:
    let n += 1;
    if n == 3:
        continue;
    if n == 6:
        break;
    output(n);
output.nl();
```

Output: `1245`.

### for

`for` walks a dictionary, text, or range:

```turtly
for ch in "abc":
    output(ch);
    output("-");
output.nl();

dict fruits = ["apple", "grape"];
for fruit in fruits:
    output.nl(fruit);

for n in range(1, 4):
    output(n);
output.nl();
```

Output:

```text
a-b-c-
apple
grape
1234
```

Loop variables remain in scope after the loop. At the top level, a loop
variable is a global, so reusing an existing global name overwrites it. Inside
a function, the loop variable is a local.

`pass` does nothing and fills an otherwise empty block:

```turtly
if true:
    pass
output.nl("after pass");
```

Output: `after pass`.

`stop;` ends the whole program immediately, even from inside a function. It is
not an error and uses exit code `0`.

```turtly
output("before");
stop;
output("never");
```

Output: `before`.

### suppress

A `suppress:` block protects its statements from runtime and unresolved-name
failures. When a statement fails, it is abandoned and execution continues with
the next statement in the block:

```turtly
suppress:
    output.nl(1 / 0);
    output.nl("this still runs");
output.nl("and so does this");
```

Output:

```text
this still runs
and so does this
```

A failing call does not run the call, and a failing value expression does not
print a partial value. Syntax and lexer errors are never hidden.

`suppress();` on its own line protects the whole enclosing function, or the
whole main program when used at the top level. It may appear anywhere in the
body, including after code it protects.

```turtly
func risky():
    suppress();
    output.nl(1 / 0);
    output.nl("inside");
risky();
output.nl("outside");
```

Output:

```text
inside
outside
```

`stop` is not suppressed: it still ends the program.

**Exercise.** Print the numbers 1 to 20, replacing multiples of 3 with `Fizz`,
multiples of 5 with `Buzz`, and multiples of both with `FizzBuzz`.

## 14. Functions

Declare a function with `func`, parameters in parentheses, a colon, and an
indented body. Use `return` to give a value back.

```turtly
func double(n):
    return n * 2;

output.nl(double(4));
```

Output: `8`.

A function with no `return`, or a bare `return;`, produces `null`:

```turtly
func nothing():
    let x = 1;
func bare():
    return;
output.nl(nothing(), bare());
```

Output: `null null`.

Functions are declared at the top level and may be called before their
declaration. A duplicate function name is an error.

### Defaults and named arguments

Parameters may have defaults, and defaults must come after parameters without
defaults. A call may use positional values, named values, or both; positional
values must come first.

```turtly
func greet(name, punctuation="!"):
    return "Hello, " + name + punctuation;

output.nl(greet("Turtly"));
output.nl(greet(name="Turtly", punctuation="?"));
```

Output:

```text
Hello, Turtly!
Hello, Turtly?
```

Missing, extra, duplicate, and unknown arguments are friendly compile errors.
A default expression is evaluated in the function's own scope; it cannot refer
to another parameter by name.

`call.name(...)` is an explicit call form and is equivalent to `name(...)`.
A user function cannot be named `call`.

```turtly
func add(a, b):
    return a + b;
output.nl(call.add(2, 3));
```

Output: `5`.

### Recursion

Turtly permits recursion. The VM stops after 1000 nested calls, so every
recursive function needs a stopping condition.

```turtly
func factorial(n):
    if n <= 1:
        return 1;
    return n * factorial(n - 1);

output.nl(factorial(6));
```

Output: `720`.

If the limit is reached, the error explains that the function is probably
calling itself forever. Recursion uses heap-allocated VM frames, not the Rust
call stack.

### Scope and global

Inside a function, `let` creates a local variable. A local hides a global with
the same name for the rest of the function. Locals do not escape when the
function returns.

```turtly
let score = 1;
func read():
    return score;
func shadow():
    let score = 99;
    return score;
output.nl(read(), shadow(), score);
```

Output: `1 99 1`.

To change an existing global with a shortcut, add `global name` on its own line
inside the function:

```turtly
let score = 1;
func bump():
    global score
    let score += 4;
bump();
output.nl(score);
```

Output: `5`.

Without `global`, a shortcut that would change a global is a friendly error.
Writing `let score = 4;` inside a function creates a new local instead.

Functions are not values in Turtly 26.51: you cannot assign a function to a
variable or pass it as an argument. Call the function by name.

**Exercise.** Write `is_even(n)` and `is_odd(n)` using mutual recursion, then
print the result for 10 and 11.

## 15. Match

`match` compares a value with each `case` using `==`. A case may list several
values separated by commas. `case _:` matches everything and must be last.
Cases do not fall through. If nothing matches and there is no `_`, nothing
happens.

```turtly
for x in [1, 2, 3, 4]:
    match x:
        case 1, 2:
            output("low ");
        case 3:
            output("three ");
        case _:
            output("other ");
output.nl();
```

Output: `low low three other `.

`match` and `case` are soft keywords, so they can still be variable names.
A `match` block needs indented case lines; it cannot use the one-line compound
form. An earlier `case _` makes later cases unreachable, which is an error.

**Exercise.** Match a person's age into `child`, `teen`, `adult`, or `senior`
and print the result.

## 16. Input, output, and suppression

`output(...)` writes displayed values separated by spaces. `output.nl(...)`
does the same and then writes a newline. Zero values are allowed:

```turtly
output();
output.nl();
output.nl("after an empty line");
```

Output: one empty line, then:

```text

after an empty line
```

`output` and `output.nl` accept at most 255 values in one call.

`input(prompt?)` writes an optional prompt, reads one line, and removes the line
ending. It returns text.

```turtly
let name = input("Your name: ");
output.nl("Hello, " + name);
```

With the input `Turtly`, the output is:

```text
Your name: Hello, Turtly
```

At end of input, `input()` raises a friendly runtime error. An exported app
without input permission also raises a friendly error rather than hanging or
crashing.

When a `suppress` block catches an error, the error is hidden by default. To see
it, run with `--show-suppressed`:

```sh
turtly run program.trtl --show-suppressed
```

Or set the environment variable:

```sh
TURTLY_SHOW_SUPPRESSED=1 turtly run program.trtl
```

Caught errors are written to stderr in this form:

```text
Suppressed error at line 2: I can't divide by zero.
```

`turtly check` does not run the program, so it cannot show suppressed runtime
errors.

**Exercise.** Ask for a name and a favourite number, then print a sentence using
both. Run it once with input and once with no input to see the end-of-input
error.

## 17. Errors, limits, and debugging

Turtly reports lexer, parser, compiler, runtime, I/O, and usage errors with one
friendly shape: `Oops!`, a line number, a message, and the source line.

A compile error example:

```text
Oops! Line 2: I don't know a variable called `missing`. Declare it first with `let missing = ...;`.
      return missing + 1;
```

A runtime error example:

```text
Oops! Line 2: There is no key `b` in this dictionary.
  output.nl(d["b"]);
```

`turtly check file.trtl` catches compile errors only. `turtly run file.trtl`
catches both. Exit code `1` means a language error, and exit code `2` means a
usage error.

Common errors and what they mean:

| Message | Cause |
| --- | --- |
| `I don't know a variable called ...` | A name was used before `let`, or a function does not see a local |
| `There is no key ...` | Reading a keyed dictionary with a missing key |
| `There is no dictionary position ...` | A positional index is out of range |
| `I can't divide by zero.` | `/`, `~/`, or `%` with a zero divisor |
| `Use == to compare ...` | A single `=` was used in a condition |
| `... can't be changed` | A constant or a constant dictionary was changed |
| `Turtly doesn't allow chained comparisons ...` | `1 < 2 < 3` was written |
| `I stopped after 1000 nested function calls.` | Recursion has no stopping condition |
| `input(...) reached the end of the input.` | More input was requested than the host supplied |

Limits protect the runtime from runaway work:

- parser nesting: 400;
- nested function calls: 1000;
- dictionary items: 10,000,000;
- text repetition result: 64 MiB;
- rounding precision: 1000;
- arguments to `output` or `output.nl`: 255.

Limits produce friendly errors, not panics. They are not a security sandbox:
a Turtly program can still use CPU and memory up to those bounds.

A practical debugging loop:

1. Run `turtly check` to catch syntax and name errors.
2. Run the smallest program that shows the problem.
3. Add `output` calls around the suspicious value.
4. Wrap risky calls in `suppress:` and rerun with `--show-suppressed`.
5. Read the line and source text in the error; it points at the statement that
   failed.

**Exercise.** Write a program with a missing key, run it, then fix it. Repeat
with a division by zero inside a `suppress` block and view the suppressed error.

## 18. Projects

`turtly new my_app` creates a small project:

```sh
turtly new my_app
cd my_app
turtly run main.trtl
```

The folder contains:

```text
my_app/
  main.trtl
  turtly.toml
  README.md
```

`turtly.toml` records the metadata used by `turtly export`:

```toml
name = "My App"
id = "my-app"
version = "0.1.0"
entry = "main.trtl"
permissions = ["console", "input", "filesystem"]
```

Fields:

- `name` is the display name. It defaults to a title-cased version of the file
  stem.
- `id` is the package and executable identifier. It is sanitised to lowercase
  letters, digits, and hyphens.
- `version` is the package version. It defaults to `0.1.0`.
- `entry` records the entry filename in package metadata.
- `permissions` is a list containing `console`, `input`, and/or `filesystem`.
  An omitted list means `console` and `input`. Console is always granted for
  the console runtime; `--no-input` removes input permission for an export.
  `filesystem` is off unless it is listed, and it enables the path file
  methods.

The TOML reader accepts one `key = value` pair per line. Text values use single
or double quotes. Unknown keys are ignored.

`turtly new` refuses to write into a folder that already contains files.
Exported metadata can also be overridden on the command line with `--name`,
`--version`, `--icon`, and `--file-icon`.

**Exercise.** Create a project called `greeting_card`, change its display name
and version in `turtly.toml`, and run it.

## 19. The command line

The full command line is:

```text
turtly run <file.trtl> [--show-suppressed]
turtly check <file.trtl>
turtly new <folder>
turtly install
turtly export <file.trtl> [--format <format>] [--out <path>]
              [--name <name>] [--version <version>]
              [--icon <png>] [--file-icon <png>]
              [--sign <identity>] [--no-input]
turtly info <file>
turtly --help
turtly --version
```

Running `turtly <file.trtl>` without a command is the same as `turtly run
<file.trtl>`. Running the binary with no arguments prints help. When the binary
contains an embedded app, starting it with no arguments runs that app; starting
it with arguments uses the normal command line.

`turtly info file.trtl` reports the instruction count and top-level counts:

```text
Turtly source: hello.trtl
Instructions: 5
Functions: 0
Globals: 0
```

`turtly info app` reports the embedded metadata:

```text
Turtly app: My App (my-app)
Version: 1.2.3
Entry: main.trtl
Permissions: console, input
Source: 1234 bytes
```

Exit codes are `0` for success, `1` for a Turtly error, and `2` for a usage
error. `--show-suppressed` prints errors caught by `suppress` blocks to stderr.
The environment variable `TURTLY_SHOW_SUPPRESSED=1` does the same.

On Linux, `turtly install` writes the desktop entry, MIME XML, icons, and
launcher into the current user's XDG directories, refreshes the caches when the
platform tools are available, and sets Turtly as the default `.trtl` handler.
Run it again after moving the binary, because the desktop entry uses the
absolute path of the running executable.

**Exercise.** Run `turtly --version`, `turtly --help`, `turtly check` on a valid
file, `turtly info` on the same file, and `turtly info` on an exported app.
Compare the outputs.

## 20. Packaging and sharing apps

`turtly export` compiles the source to check it, reads the nearby
`turtly.toml`, and embeds the source, manifest, and permissions in a copy of the
runtime binary. The source is compiled at startup, so an exported app does not
need the original `.trtl` file.

On Linux and Windows, the payload is appended and ends with a checked trailer
holding its length and CRC32, then a reserved word and the marker
`TURTLYEMBED0001`. On macOS, the payload lives
in a read-only `__TURTLY` Mach-O segment, and the finished file is signed with
`codesign`. Signing last is what makes the signature cover the payload.

Export formats:

| Format | Output | Requirement |
| --- | --- | --- |
| `app` | One runnable file with the program embedded | None |
| `zip` | Portable ZIP with Linux and Windows install helpers | None |
| `tar.gz` | Portable Linux archive with desktop and MIME files | None |
| `appimage` | One-file Linux application | `mksquashfs` |
| `deb` | Debian/Ubuntu package with `.trtl` association | None |
| `rpm` | Fedora/RHEL package with `.trtl` association | `nfpm` |
| `aur` | Source and prebuilt-binary AUR recipe folders | None |

Build a standalone app:

```sh
turtly export hello.trtl --format app
./hello
```

`--out` chooses the output path. Without it, `app` uses the sanitised app id.
The other formats choose a matching filename. `--name` and `--version` override
the manifest; `--icon` and `--file-icon` choose PNG icons; `--no-input` removes
the input permission.

The exported app runs its embedded program when started with no arguments. It
still accepts normal Turtly command-line arguments, so `./hello --version`
prints the Turtly version instead of running the embedded program.

Permissions are enforced at runtime. Without `input` permission, `input()`
returns a friendly error. Without `filesystem` permission, path file methods
return a friendly error. Console output is always allowed because the runtime
is a console program.

On macOS, app exports are ad-hoc signed by default. Pass `--sign "Developer ID
Application: ..."` with `--format app` to use a real identity. `--sign` is valid
only for app exports on macOS. An unsigned or ad-hoc app downloaded from the
internet must be allowed in System Settings, Privacy & Security. Ad-hoc signing
is not notarisation and does not replace a Developer ID.

The ZIP and tar.gz outputs include desktop entries, MIME XML, README files,
install helpers, the app icon, and the turtle document icon. The deb and rpm
packages install into system paths through the package manager. AUR output is a
recipe skeleton: host the source or binary at a stable release URL, update the
`source` entries, and refresh the checksums before uploading.

AppImage needs `mksquashfs` from squashfs-tools. RPM needs `nfpm` on `PATH` or
at `TURTLY_NFPM`. The AppImage runtime bundled with Turtly is x86_64 only.

Before sharing an app:

1. Run it from a folder where the original source is hidden or deleted.
2. Run `turtly info` on the exported file.
3. Test the package on a clean user account or virtual machine.
4. Check the platform warning flow for unsigned apps.

**Exercise.** Export the greeting card as `app`, move it to a different folder,
and run it without the source file. Then export a `.tar.gz` and inspect its
contents.

## 21. The editor workflow

The extension in [editors/vscode](editors/vscode) provides:

- TextMate syntax highlighting for `.trtl` files;
- snippets for common declarations, loops, functions, and match blocks;
- a Turtly file icon theme;
- Run and Check commands that call the real binary in the integrated terminal.

The extension first looks for Turtly on `PATH`, then in common per-user install
locations. Set `turtly.executablePath` if the binary is elsewhere.

Build the extension with the Python standard library:

```sh
cd editors/vscode
python3 build_vsix.py
```

Install the VSIX in VS Code:

```sh
code --install-extension dist/turtly-0.1.4.vsix
```

Install it in VSCodium:

```sh
codium --install-extension dist/turtly-0.1.4.vsix
```

For Flatpak VSCodium:

```sh
flatpak run com.vscodium.codium --install-extension dist/turtly-0.1.4.vsix
```

The extension is also listed on
[Open VSX](https://open-vsx.org/extension/ennouhiadam/turtly); search for Turtly
in VSCodium's Extensions view.

The grammar test checks the syntax highlighting rules against every example.
A good recording workflow is: keep the Run command bound to a shortcut, keep a
terminal open, and use `turtly check` before each run.

**Exercise.** Open the project from chapter 18, use the file icon theme to find
`main.trtl`, insert a function snippet, and run it from the editor.

## 22. Embedding Turtly in Rust

The crate is both a library named `turtly` and a binary named `turtly`. The
library exposes `compile`, `run_source`, `Vm`, `RunConfig`, `Value`, `Host`,
`InMemoryHost`, `Error`, and the parser, compiler, bytecode, and host modules.

The shortest embedding uses `run_source` and an in-memory host:

```rust
use turtly::{run_source, InMemoryHost, RunConfig};

fn main() {
    let mut host = InMemoryHost::new();
    run_source(
        "output.nl(\"hello from the library\");",
        &mut host,
        RunConfig::default(),
    )
    .expect("the program should run");
    print!("{}", host.stdout());
}
```

For more control, compile once and run the bytecode with a real terminal host:

```rust
use turtly::compile;
use turtly::host::StdioHost;
use turtly::vm::{RunConfig, Vm};

fn main() {
    let program = compile("output.nl(6 * 7);").expect("the program should compile");
    let mut host = StdioHost::new();
    Vm::new(program, &mut host, RunConfig::default())
        .run()
        .expect("the program should run");
}
```

Every front end implements `Host`:

```rust
pub trait Host {
    fn write(&mut self, text: &str) -> Result<(), String>;
    fn read_line(&mut self, prompt: &str) -> Result<Option<String>, String>;
    fn write_stderr(&mut self, text: &str) -> Result<(), String>;
    fn file_create(
        &mut self,
        directory: &str,
        name: &str,
        contents: Option<&str>,
    ) -> Result<(), String>;
    fn file_trash(&mut self, directory: &str, name: &str) -> Result<(), String>;
    fn dir_list(&mut self, directory: &str) -> Result<Vec<String>, String>;
    fn file_read(&mut self, file: &str) -> Result<String, String>;
    fn file_write(&mut self, file: &str, contents: &str) -> Result<(), String>;
}
```

`InMemoryHost` records stdout, stderr, prompts, and queued input for tests, and
it uses the real filesystem for path methods. `StdioHost` uses the real terminal
and filesystem. `PermissionHost` wraps another host and enforces the `console`,
`input`, and `filesystem` permissions for exported apps.

The VM never performs I/O directly. A GUI, game loop, editor, or test harness
can supply its own host without changing the language core.

**Exercise.** Embed a program that prints your name and run it from
`cargo run`.

## 23. Testing, benchmarks, and the repository

Run the test suite:

```sh
cargo test
```

Useful subsets:

```sh
cargo test --test language
cargo test --test packaging
cargo test --test docs
cargo test --test repository_hygiene
```

The language tests cover lexer, parser, compiler, VM, values, and errors. The
packaging tests export real apps and inspect archives. The documentation test
extracts every `turtly` block from this tutorial and the other Markdown files,
compiles it, runs it, and checks that it prints output. The hygiene test rejects
comments in repository source files and scans the full git history for secrets,
private keys, personal paths, and unapproved email addresses.

Before committing, run:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

The benchmark suite compares Turtly with CPython, Lua, QuickJS, and Node.js on
the same machine, with process startup included. Python and Lua are interpreter
references; QuickJS is a small interpreter; Node.js is a JIT runtime and is
reported separately. Results are medians of seven runs after one warm-up. The
method and environment are in [bench/readme.md](bench/readme.md), and the
numbers are in [bench/results.md](bench/results.md).

**Exercise.** Run `cargo test --test docs` after changing one example in this
tutorial. Then run the full check.

## 24. A complete project and next steps

This program combines dictionaries, functions, constants, ranges, paths, match,
and text methods. It prints a small reading list.

```turtly
const dict SETTINGS = ["title": "Reading list", "limit": 3];
path library = "/srv/reader" + "/" + "/books";

func describe(book, rating):
    match rating:
        case 5:
            return book.cap() + " is excellent";
        case 4:
            return book.cap() + " is good";
        case _:
            return book.cap() + " is on the list";

dict books = [
    "turtly": 5,
    "rust": 4,
    "design": 3,
];

output.nl(SETTINGS["title"]);
output.nl("Library: " + library);
let shown = 0;
for name in books:
    if shown < SETTINGS["limit"]:
        output.nl(describe(name, books[name]));
        let shown += 1;
output.nl("Books: " + len(books));
```

Output:

```text
Reading list
Library: /srv/reader/books
Turtly is excellent
Rust is good
Design is on the list
Books: 3
```

The `for` loop walks keyed dictionary keys in insertion order. `books[name]`
looks up the rating. `describe` uses `match` to choose a sentence. The constant
dictionary cannot be changed, and the path is normalised before display.

Good next projects:

- a unit converter with named functions and named arguments;
- a quiz that reads three answers and prints a score;
- a text report that counts words and finds the longest word;
- a small game loop that uses `random`, `sleep`, and `suppress`;
- a packaged tool with a custom icon and version.

When you are ready for the full rules, read [docs/spec.md](docs/spec.md). For
packaging every format and the Rust API, read
[documentation.md](documentation.md). For the planned visual app layer, read
[docs/app_syntax.md](docs/app_syntax.md), remembering that it is a design
preview for a later release.

**Final exercise.** Package the reading list as an app, run it from a folder
without the source, and use `turtly info` to confirm its metadata.

## 25. Quick reference

### Keywords

`let`, `path`, `dict`, `const`, `if`, `elif`, `else`, `while`, `for`, `in`,
`func`, `return`, `break`, `continue`, `pass`, `stop`, `suppress`, `and`,
`or`, `not`, `global`, `null`, `true`, `false`.

Soft keywords: `match`, `case`.

Reserved line starters for future features: `class`, `id`, `page`, `window`,
`icon`, `set`, `enable`, `disable`, `tab`, `name`, `button`, `dropdown`,
`image`, `upload`, `video`, `yield`.

### Built-in functions

| Function | Arguments | Result |
| --- | --- | --- |
| `output(...)` | zero or more values | Writes values separated by spaces |
| `output.nl(...)` | zero or more values | Writes values and a newline |
| `input(prompt?)` | optional text prompt | Reads one line of text |
| `len(value)` | text, path, dictionary, or range | Count as an int |
| `str(value)` | any value | Displayed form as text |
| `int(value)` | number or text | Whole number |
| `float(value)` / `flt(value)` | number or text | Decimal number |
| `bool(value)` / `boolean(value)` | any value | Boolean from truthiness |
| `abs(n)` | number | Absolute value |
| `floor(n)` | number | Largest whole number at or below `n` |
| `ceil(n)` | number | Smallest whole number at or above `n` |
| `sqrt(n)` | non-negative number | Square root as a float |
| `min(a, b)` | two numbers | Smaller number |
| `max(a, b)` | two numbers | Larger number |
| `range(start, stop)` | two whole numbers | Inclusive range value |
| `round(n)` | number | Nearest whole number as an int |
| `sleep(seconds)` | non-negative number | Pauses, then produces `null` |
| `random(value)` | dictionary or text | One value or character |
| `random(a, b)` | two numbers | Random value between the bounds |

### Operator precedence

From lowest to highest: `or`; `and`; `not`; comparisons and `in`; `+` `-`;
`*` `/` `~/` `%`; unary `+` `-`; `**`; calls, methods, and indexing.

### Value display

- `null` displays as `null`.
- Booleans display as `true` and `false`.
- Whole floats display without a decimal part.
- Positional dictionaries display as `[a, b]`.
- Keyed dictionaries display as `[key: value, key: value]`.
- Ranges display as `range(start, stop)`.
- Paths display in normalised text form.

### Common commands

```sh
turtly run program.trtl
turtly check program.trtl
turtly new my_app
turtly install
turtly export program.trtl --format app
turtly info program.trtl
turtly --version
```
