# Turtly language specification

This document describes Turtly v26.51.3 as implemented by this repository. It is
the source of truth for language behaviour and for the integration tests in
`tests/language.rs`. New to the language? Start with the
[tutorial](../tutorial.md). For the command line, editor, exports, and Rust API,
see [documentation.md](../documentation.md). For what 26.51.3 does not do, see
[limitations.md](limitations.md).

## Contents

1. [Source files](#1-source-files)
2. [Comments](#2-comments)
3. [Text values](#3-text-values)
4. [Numbers](#4-numbers)
5. [Names and keywords](#5-names-and-keywords)
6. [Values and collections](#6-values-and-collections)
7. [Methods](#7-methods)
8. [Casts](#8-casts)
9. [Operators](#9-operators)
10. [Variables, constants, scope, and global](#10-variables-constants-scope-and-global)
11. [Statements](#11-statements)
12. [Built-in functions](#12-built-in-functions)
13. [Rounding](#13-rounding)
14. [Lists, records, and enums](#14-lists-records-and-enums)
15. [Modules, function values, and try/catch](#15-modules-function-values-and-trycatch)
16. [Errors](#16-errors)
17. [Limits](#17-limits)
18. [Execution model](#18-execution-model)
19. [Worked example](#19-worked-example)

## 1. Source files

Turtly programs use the `.trtl` extension and UTF-8 text. The lexer accepts LF,
CRLF, and lone CR line endings, and strips an optional UTF-8 byte-order mark at
the start of the file. Source lines are reported with 1-based line numbers.

Statements normally end with a semicolon or a newline. A semicolon can separate
several statements on one line. A colon introduces a block. Block bodies are
either an indented set of lines or simple statements on the same line after the
colon.

Indentation uses spaces, and a tab counts as four spaces. An indented line
starts a block. A dedent returns to an earlier indentation width. Every dedent
must match a width that was used earlier. Blank lines and lines that contain
only spaces or tabs do not affect indentation. Indentation is ignored inside
unclosed parentheses or brackets, so calls and dictionary literals may span
several lines.

The first non-empty line of a program must not be indented.

A shebang line is not special. Programs are loaded as files by the command
line, not executed directly by the operating system. A file may import
exported functions from other files with relative paths; see section 15.

## 2. Comments

Turtly comments start with two slashes and end with the next two slashes:

```text
output.nl("visible"); // this is hidden // output.nl("visible again");
```

A comment may span lines. The opening and closing markers are both required.
An opening marker without a closing marker is a lexer error. Comment text is
replaced with spaces before tokenising, so line numbers and error locations are
preserved. Two slashes inside a quoted text value are ordinary text, not a
comment.

Because the closing marker is required, a line comment needs its own closing
marker on the same line. A slash pair at the end of a line continues the
comment across the following lines until another slash pair appears.

## 3. Text values

Text uses single or double quotes. The same quote must close the value. Text
may contain newlines. A backslash escapes the active quote and a backslash;
any other backslash is kept as written. There are no escape sequences for
tabs, newlines, or Unicode code points.

```turtly
output.nl("single 'quotes' inside");
output("double \"quotes\" inside");
output.nl("a backslash: \\");
```

Text is stored as UTF-8. Length and iteration count Unicode characters, not
bytes.

## 4. Numbers

Turtly has two number types:

- `int`, a signed 64-bit whole number.
- `float`, an IEEE-754 double-precision decimal number.

A literal made only of digits is an `int`. A literal with a fractional part or
an exponent is a `float`. A leading sign is a unary operator, not part of the
literal. Underscores are not allowed. Infinite and not-a-number literals are
rejected, as is a number immediately followed by an identifier character.

```turtly
output.nl(7);
output.nl(7.0);
output.nl(2 ** 10);
output.nl(7 / 2);
```

Whole values display without a decimal part: `7.0` displays as `7`, and `-0.0`
displays as `0`. A whole literal that is too large for 64 bits is a friendly
error that suggests adding `.0`.

Arithmetic follows these rules:

- `+`, `-`, and `*` return an `int` when both sides are `int`. An answer that
  does not fit in 64 bits is a friendly error suggesting `float(...)`.
- If either side is a `float`, the answer is a `float`.
- `/` always returns a `float`, even when both sides are whole numbers.
- `~/` is whole division. Two whole numbers give an `int`; if either side is a
  decimal number, the answer is a decimal number. It rounds down, toward
  negative infinity.
- `%` follows the sign of the divisor. Two whole numbers give an `int`;
  otherwise the answer is a decimal number.
- `**` returns an `int` when the base is an `int` and the exponent is a
  non-negative `int`. Any other case returns a `float` or a friendly error.
- An `int` and a `float` compare by numeric value, so `3 == 3.0` is true.

## 5. Names and keywords

A name starts with a Unicode alphabetic character or an underscore. It
continues with Unicode alphanumeric characters or underscores.

Hard keywords cannot be used as names: `let`, `path`, `dict`, `list`, `record`,
`enum`, `const`, `if`, `elif`, `else`, `while`, `for`, `in`, `func`, `return`,
`break`, `continue`, `pass`, `stop`, `suppress`, `try`, `catch`, `import`,
`export`, `and`, `or`, `not`, `global`, and `null`. `true` and `false` are also
reserved, and are accepted in any letter case.

`match` and `case` are soft keywords. They start a match block only at the start
of a statement and only in the shapes described below. They are still legal
variable names, for example `let match = 2; let case = 3;`.

The following soft keywords are reserved for future language features and cannot start a
line yet: `class`, `id`, `page`, `window`, `icon`, `set`, `enable`, `disable`,
`tab`, `name`, `button`, `dropdown`, `image`, `upload`, `video`, and `yield`.
They are still legal inside expressions and after `let`, for example
`let window = 3;`.

Turtly always spells the colour type and keyword `color`. Writing `colour`
anywhere is a friendly error that asks for `color`.

Built-in function names cannot be redefined by a user function.

## 6. Values and collections

Turtly has these value types:

- `null`, the deliberate empty value.
- booleans, written `true` and `false`.
- `int` and `float` numbers.
- text.
- paths.
- positional and keyed dictionaries.
- lists.
- records.
- enums.
- ranges, produced by `range(start, stop)`.
- top-level functions, used as values.

There is no tuple, set, class, or inheritance type. A variable that has been
declared but not assigned yet is uninitialised. Reading it is a runtime error.

### Dictionaries

Dictionaries are written with square brackets and hold any values. There are two
literal shapes: positional dictionaries list values, and keyed dictionaries pair
each key with a value using `key: value`. Dictionary names are plain names, with
no `dict.` prefix:

```turtly
dict fruits = ["apple", "grape", 50 + " Calories", null];
dict scores = ["alice": 95, "bob": 87];
dict nested = [1, ["two", 3], true];
output.nl(fruits);
output.nl(scores);
output.nl(nested);
```

A literal must use one shape or the other, never both. Keys may be any value, so
text keys, number keys, and mixed keys are all allowed. Equal keys keep their
first position, and assigning an existing key updates that entry:

```turtly
dict scores = ["alice": 95, "bob": 87];
scores["charlie"] = 92;
scores["alice"] = 100;
output.nl(scores["alice"]);
output.nl(scores["charlie"]);
```

The `dict` keyword declares the name. After that, use the name by itself to
read the collection, index it, update an item, add an item, or remove an item. A
dictionary declaration requires a `[ ]` literal on the right side. The old
dotted form `dict.fruits` is a friendly error.

Positional indexes start at 1. Negative indexes count from the end, so `-1` is
the last item. Reading or writing an out-of-range position is a friendly runtime
error. Indexes for a positional dictionary must be whole numbers.

```turtly
dict fruits = ["apple", "grape"];
fruits[1] = "melon";
fruits.add("pear");
fruits.remove(-1);
output.nl(fruits[1]);
output.nl(fruits[-1]);
```

For a keyed dictionary, reading with a missing key and removing a missing key
are friendly runtime errors. Writing a missing key inserts a new entry at the
end. `add(value)` appends one value and works only on positional dictionaries;
keyed dictionaries use `dictionary[key] = value;`. `remove(position)` removes a
1-based positional entry, while `remove(key)` removes a keyed entry. All
mutation changes the dictionary in place. There is no tuple type, no set type,
and no brace-literal collection syntax.

Iterating a positional dictionary yields its values. Iterating a keyed
dictionary yields its keys. Two keyed dictionaries are equal when they contain
the same key-value pairs, regardless of insertion order. Positional dictionaries
compare equal when they contain equal values in the same order. A positional
dictionary displays as `[value, value]`; a keyed dictionary displays as
`[key: value, key: value]`.

### Lists

A list is a separate ordered mutable collection declared with `list` and a
positional `[ ]` literal. Lists returned by `split`, `keys`, `values`, and
`enumerate` are also real lists:

```turtly
list fruits = ["apple", "grape"];
fruits.add("pear");
fruits[1] = "melon";
output.nl(fruits);
output.nl(fruits[-1]);
```

A bare `[1, 2]` literal remains a positional dictionary when it is not on the
right side of a `list` declaration or returned by a built-in. Lists and
positional dictionaries display with brackets but are different types and never
compare equal to each other. See section 14 for list rules.

### Paths

A path value comes from `path name = expression;`. The right side must produce
text. Backslashes become forward slashes, and repeated slashes collapse to one.
A dot path component is preserved. Paths display like text, but they are a
different type and do not equal an identical text value.

```turtly
path assets = "~\\game\\\\assets\\Logo.ico";
output.nl(assets);
```

A path can also be read-only:

```turtly
const path CONFIG = "~/turtly/config.txt";
output.nl(CONFIG);
```

`const path` checks the same read-only rules as any other constant. A later
`let`, `path`, or `const` cannot replace the name.

Path methods touch the filesystem. A relative path is resolved from the
program's working directory, `~` means the user's home folder, and `~` must be
alone or followed by `/`. Exported apps need the `filesystem` permission in
`turtly.toml`; a denied call is a friendly runtime error.

- `list()` requires the path to be a folder. It returns a positional dictionary
  of entry names, sorted alphabetically.
- `file.create(name)` requires the path to be a folder. It creates `name` inside
  that folder. `file.create(name, contents)` also writes `contents`. The name
  cannot be empty, `.`, `..`, or contain a slash or backslash. The file must not
  already exist.
- `file.trash(name)` requires the path to be a folder. It moves the regular
  file `name` inside that folder to the system trash on Linux and macOS, or to
  `%LOCALAPPDATA%\Turtly\Trash` on Windows.
- `write(contents)` requires a file path, not a folder. It creates the file when
  it is missing or replaces its contents. The parent folder must exist.
- `read()` requires a file path, not a folder. It returns UTF-8 text up to
  64 MiB. A missing file, a folder, invalid UTF-8, and a larger file are friendly
  errors.

`file.create` and `write` return `null`; `file.trash` returns `null`; `list`
returns a positional dictionary; `read` returns text.

## 7. Methods

Methods can be called on any value or expression. Text methods return new text
and never change the original value:

| Method | Works on | Result |
| --- | --- | --- |
| `len()` | text, path, list, dictionary, range | Character count, item count, or range size |
| `contains(item)` | text, list, dictionary | Text contains a text piece; list or positional dictionary contains an equal value; keyed dictionary contains a key |
| `cap()` | text | First character uppercase, remaining characters lowercase |
| `caps()` | text | The first letter of each word uppercase |
| `up()` | text | All characters uppercase |
| `low()` | text | All characters lowercase |
| `count(item)` | text, list, dictionary | Number of non-overlapping text matches, matching values, or matching keyed keys |
| `find(item)` | text, list, dictionary | 1-based position of the first match, or `-1` |
| `add(item)` | list, positional dictionary | Appends one item and changes the value in place |
| `insert(position, value)` | list | Inserts before a 1-based or negative position and changes the list |
| `remove(item)` | list, dictionary | Removes one list item at a 1-based or negative position, one positional dictionary item, or one keyed entry; lists return the removed item, dictionaries return `null` |
| `pop()` | list | Removes and returns the final item |
| `sort()` | list of only numbers or only text | Sorts the list in place |
| `sum()` | list | Sums numeric items and returns their number sum |
| `keys()` | keyed dictionary | List of keys in insertion order |
| `values()` | keyed dictionary | List of values in insertion order |
| `enumerate()` | list, dictionary | List of two-item positional dictionaries: `[index, value]` for lists and positional dictionaries, or `[key, value]` for keyed dictionaries |
| `split(separator)` | text | List of text pieces; an empty separator splits into characters |
| `join(separator?)` | list, dictionary | Joins the list's values, a positional dictionary's values, or a keyed dictionary's keys, with an optional separator (empty by default) |
| `trim()` | text | Removes leading and trailing whitespace |
| `replace(old, new)` | text | Replaces every occurrence of `old` with `new` |
| `starts_with(prefix)` | text | `true` when the text starts with the text `prefix` |
| `ends_with(suffix)` | text | `true` when the text ends with the text `suffix` |
| `file.create(name, contents?)` | path to a folder | Creates a file inside the folder |
| `file.trash(name)` | path to a folder | Moves a file inside the folder to the trash |
| `list()` | path to a folder | Sorted positional dictionary of entry names |
| `write(contents)` | path to a file | Creates or replaces the file |
| `read()` | path to a file | Reads UTF-8 text |

`sort()` needs every item to be a number or every item to be text. A mixed list
or a list with other types is a friendly error. Numeric lists sort by numeric
value, so `[10, 2, 33, -4]` sorts to `[-4, 2, 10, 33]`. `sum()` needs only
numbers and errors on overflow or mixed types. `keys()` and `values()` require a
keyed dictionary; positional dictionaries use positions instead.

`map(function)`, `filter(function)`, and `reduce(function)` are reserved list
methods for a later release. They require closures and currently return a
friendly runtime error instead of running.

```turtly
output.nl("hello world".cap());
output.nl("hello world".caps());
output.nl("banana".count("an"));
output.nl("banana".find("na"));
output.nl("  Ada, Eve  ".trim().split(", ").join("|"));
output.nl("banana".replace("a", "o"), "|", "Ada".starts_with("A"));
dict fruits = ["apple", "grape"];
fruits.add("pear");
output.nl(fruits.contains("pear"));
output.nl(fruits.len());
```

`len(x)` is the same as `x.len()`. The `contains` operator was removed; use a
method or `in`.

```text
path notes = "~/turtly-notes";
notes.file.create("today.txt", "hello");
output.nl(notes.list());
path today = notes + "/today.txt";
output.nl(today.read());
today.write("goodbye");
notes.file.trash("today.txt");
```

## 8. Casts

| Call | Result |
| --- | --- |
| `str(value)` | The displayed form as text |
| `int(value)` | A whole number |
| `float(value)` or `flt(value)` | A decimal number |
| `bool(value)` or `boolean(value)` | A boolean from the truthiness rules |

`int(number)` truncates toward zero, so `int(3.9)` is `3` and `int(-3.9)` is
`-3`. `int(text)` accepts an optionally signed whole-number string. Passing
decimal text such as `int("3.7")` is a friendly error that suggests
`float("3.7")`. `float(text)` accepts a decimal-number string.

Truthiness follows Python's shape, so `bool("false")` is `true` because the text
is not empty. Only `bool("")`, `bool(0)`, `bool(0.0)`, `bool(null)`, and
`bool(false)` are false. An empty list, empty path, empty dictionary, and empty
range are false too.

## 9. Operators

Arithmetic and comparison operators, from lowest to highest precedence:

| Level | Operators | Notes |
| --- | --- | --- |
| 1 | `or` | Short-circuit, returns an operand |
| 2 | `and` | Short-circuit, returns an operand |
| 3 | `not` | Unary |
| 4 | `==` `!=` `<` `<=` `>` `>=` `in` `not in` | Not chainable |
| 5 | `+` `-` | Left associative |
| 6 | `*` `/` `~/` `%` | Left associative |
| 7 | unary `+` `-` | Prefix |
| 8 | `**` | Right associative, binds before unary minus |
| 9 | calls, methods, indexing | Postfix |

A chained comparison such as `1 < 2 < 3` is a parse error; write
`1 < 2 and 2 < 3`.

`+` adds two numbers. If either side is text, a path, or a dictionary, `+`
returns text made from the displayed forms of both sides; use `str(...)` to join
a list, record, or enum to other values. Other arithmetic requires numbers.
`/` is ordinary division and rejects division by zero. `~/` is floor division.
`%` is modulo with the same sign as the divisor. `**` is exponentiation and
rejects a zero base with a negative exponent and a negative base with a
fractional exponent. Arithmetic results must be finite.

`*` multiplies two numbers, or repeats text when one side is text and the
other is a non-negative whole number. Text repetition may not exceed 64 MiB.

`==` compares values. Numbers compare by numeric value across `int` and
`float`; dictionaries, lists, and records compare deeply, and keyed dictionaries
compare by key-value pairs regardless of insertion order. Records also compare
by record name and field order, names, and values. Enums compare equal when both
enum name and case match. Lists and positional dictionaries are different types
and are unequal. Cycles are handled safely in display and equality. Other
different types are unequal. `!=` is not-equal. A single `=` is only valid in a
declaration, an item or field assignment, or a named argument. Writing `=` in a
condition is a friendly error that asks for `==`.

Ordering comparisons work only between two numbers, two text values, or two
paths.

`in` tests whether a value is an item in a list or positional dictionary,
whether a key exists in a keyed dictionary, or whether a piece of text appears
inside text. `not in` is its negation.

`and` and `or` return one of their operands and short-circuit. Their truthiness
rules are:

- `null` is false.
- `false` is false.
- zero is false.
- empty text, empty path, empty dictionary, empty list, and empty range are
  false.
- everything else is true, including non-empty lists and dictionaries, records,
  enums, and functions.

## 10. Variables, constants, scope, and global

`let name = value;` declares or updates a variable. At the top level, the name
is a global.

`const name = value;` declares a read-only constant. The right side can be any
expression. A constant cannot be reassigned with `let`, a shortcut assignment,
or another `const` declaration, and a local or parameter cannot hide it:

```turtly
const PI = 3.14159;
const dict CONFIG = ["debug": true, "retries": 3];
output.nl(PI);
output.nl(CONFIG["retries"]);
```

`const dict name = [ ];` requires a `[ ]` literal on the right side. A plain
`const` may also hold a dictionary, list, record, or any other value.
`const path name = value;` declares a read-only path and normalises its right
side as a path. Every dictionary, list, and record reachable from a constant is
deeply read-only, including values reached through nested items, record fields,
and other names that refer to the same object. Changing any of them is a
friendly runtime error. A constant inside a function is local to that function.

```turtly
list items = [2, 1];
const frozen = items;
output.nl(frozen);
```

Inside a function, `let name = value;` makes a local variable, even when a
global with the same name exists. A local hides the global for the rest of the
function. Locals do not escape when the function returns.

A function may read a global when it has no local with that name:

```turtly
let score = 1;
func read():
    return score;
output.nl(read());
```

Changing an existing global with a shortcut needs a `global` statement on its
own line:

```turtly
let score = 1;
func bump():
    global score
    let score += 4;
bump();
output.nl(score);
```

Without `global`, a shortcut that would change a global is a friendly error.
Reading a local before it has a value is also a friendly error. Writing
`let score = 4;` inside a function is allowed; it creates a new local and does
not change the global.

Shortcut assignments are available for all arithmetic operators:

```turtly
let score = 10;
let score += 5;
let score -= 2;
let score *= 3;
let score /= 2;
output.nl(score);
```

A bare `=` after an index or record field changes that item or field:

```turtly
dict fruits = ["apple"];
list values = [1, 2];
record Point:
    x
    y

fruits[1] = "pear";
values[2] = 9;
let point = Point(1, 2);
point.x = 5;
output.nl(fruits, "|", values, "|", point);
```

To change an ordinary variable, use `let`. Constants cannot be changed after
they are declared.

`path name = value;` declares a path variable. The value must be text. A path
variable can be updated with another `path name = value;` declaration. The
`dict`, `list`, `path`, `record`, and `enum` keywords choose how a value is
created; they are not permanent types. A later `let` with the same name can bind
a new value of any type, and a later declaration can replace it again. Use
`const path` for a read-only path.

## 11. Statements

### if, elif, else

```turtly
let x = 2;
if x == 1:
    output.nl("one");
elif x == 2:
    output.nl("two");
else:
    output.nl("other");
```

Conditions use the truthiness rules above. Every branch has its own block. A
single `=` in a condition is a friendly error that asks for `==`.

### while

```turtly
let x = 0;
while x < 3:
    output.nl(x);
    let x += 1;
```

`break` leaves the nearest loop. `continue` starts the next iteration. Both are
compile errors outside a loop.

### for

```turtly
for i in range(1, 4):
    output(i);
output.nl();

dict fruits = ["apple", "grape"];
for fruit in fruits:
    output.nl(fruit);

for ch in "hé✌":
    output.nl(ch);
```

`range(start, stop)` counts from `start` through `stop`, including both bounds.
A `stop` smaller than `start` produces no iterations. Both arguments must be
whole numbers. Ranges do not allocate a collection. Lists and positional
dictionaries iterate over their items in order; keyed dictionaries iterate over
their keys in insertion order; text iterates Unicode characters in order.

### func, return, and arguments

```turtly
func greet(name, punct="!"):
    return "Hello, " + name + punct;

output.nl(greet("Turtly"));
output.nl(greet(name="Turtly", punct="?"));
```

Functions are declared at the top level and may be called before their
declaration. Arguments are passed by value, although dictionaries, lists, and
records are shared references. Parameters may have defaults, and defaults must
come after parameters without defaults.

A call may use positional values, named values, or both. Positional values must
come first. Missing, extra, duplicate, and unknown values are friendly compile
errors. A function with no `return` value, or a bare `return;`, produces `null`.

Turtly permits recursion, but the VM stops after 1000 nested function calls.
Source recursion does not consume the Rust call stack.

Top-level functions are first-class values: assign them to variables, pass them
to functions, store them in lists or dictionaries, and call them through those
values. Dynamic calls use positional arguments only. Nested functions and
lexical closures are not implemented.

`call.name(...)` is an explicit call form. It is equivalent to `name(...)`.
A user function cannot be named `call`, because `call.name()` is reserved.

### match and case

```turtly
let x = 2;
match x:
    case 1:
        output.nl("one");
    case 2, 3:
        output.nl("two or three");
    case _:
        output.nl("other");
```

`match` compares its value with each `case` using `==`. A case may list several
values separated by commas. `case _:` matches every value and must be the last
case. Cases do not fall through. Case values may be numbers, text, booleans,
`null`, and enum values such as `case Result.ok:`. If no case matches and there
is no `_`, nothing happens.

### pass, stop, break, continue

`pass` does nothing and is useful for an empty block. `stop;` ends the whole
program immediately, even from inside a function. It is not an error and does
not run any remaining statements.

### suppress

A suppress block protects its statements from runtime and unresolved-name
failures:

```turtly
suppress:
    output.nl(10 / 0);
    output.nl("this still runs");
output.nl("and so does this");
```

When a protected statement fails, that statement is abandoned and execution
continues with the next statement in the block. A failing call statement does
not run the call; a failing value expression does not print a partial value.
Syntax errors and lexer errors are never hidden.

`suppress();` on its own line marks the whole enclosing function as protected,
or the whole main program when used at the top level. It may appear anywhere in
the body, including after code that it protects.

### try, catch

`try:` followed by `catch name:` recovers from runtime and host failures. See
section 15 for details and the catch dictionary.

### One-line programs

A semicolon separates statements. A line may contain any number of simple
statements followed by at most one compound statement as the last item. The
body of that compound statement is the rest of the line.

```turtly
let x = 1; if x == 1: output.nl("yes")
```

A one-line body may contain simple statements separated by semicolons, but it
may not contain another compound statement on the same line. `elif` and `else`
need their own lines. Functions are hoisted, so a call can appear before the
function on the same line:

```turtly
output(f(3)); func f(a): return a * 2
output.nl();
```

## 12. Built-in functions

| Function | Arguments | Result |
| --- | --- | --- |
| `output(...)` | zero or more values | Writes displayed values separated by spaces |
| `output.nl(...)` | zero or more values | Same as `output`, then a newline |
| `input(prompt?)` | optional text prompt | Reads one line of text |
| `len(value)` | text, path, list, dictionary, or range | Count as an `int` |
| `str(value)` | any value | Displayed form as text |
| `int(value)` | number or text | Whole number |
| `float(value)` or `flt(value)` | number or text | Decimal number |
| `bool(value)` or `boolean(value)` | any value | Boolean |
| `abs(n)` | number | Absolute value, keeping its number type |
| `floor(n)` | number | Largest whole number at or below `n`, as `int` |
| `ceil(n)` | number | Smallest whole number at or above `n`, as `int` |
| `sqrt(n)` | non-negative number | Square root as `float` |
| `min(a, b)` | two numbers | Smaller number |
| `max(a, b)` | two numbers | Larger number |
| `range(start, stop)` | two whole numbers | Inclusive range value for `for` |
| `round(n)` | number | Nearest whole number, as `int` |
| `sleep(seconds)` | non-negative number | Pauses the program, then produces `null` |
| `random(value)` | positional dictionary, keyed dictionary, or text | One random item or character |
| `random(a, b)` | two numbers | Random value between the bounds |
| `sin(n)`, `cos(n)`, `tan(n)` | number of radians | Trigonometric value as `float` |
| `log(n)` | positive number | Natural logarithm as `float` |
| `exp(n)` | number | `e` raised to `n` as `float` |
| `clamp(value, low, high)` | three numbers | `value` limited to the range from `low` to `high` |
| `now()` | no arguments | Unix time in seconds as `float` |
| `assert(condition, message?)` | any value and optional text message | Raises a runtime error when `condition` is falsy |
| `assert_eq(actual, expected)` | two values | Raises a runtime error unless the values are equal |

Built-in functions do not accept named arguments.

`output` separates adjacent values with a single space. It adds no newline
unless `output.nl` is used. Zero arguments produce no output for `output` and a
single newline for `output.nl`. A single text argument is written exactly as
given, including embedded newlines.

`input()` writes its prompt, reads one line, and removes the line ending. At
end of input it raises a friendly runtime error. The host may deny input
permission, in which case input raises a friendly runtime error.

`random(dictionary)` picks one value from a positional dictionary or one value
from a keyed dictionary. `random(text)` picks one character.
`random(a, b)` includes both bounds. If either bound is a decimal number, the
result is a decimal number. The first bound must be no bigger than the second.
Randomness uses a clock- and process-seeded generator built from the Rust
standard library. It is suitable for games and examples, not for passwords or
security tokens.

`sleep(seconds)` blocks the program for that many seconds, including fractional
seconds, and produces `null`. It rejects negative, non-finite, and overflowing
durations with friendly runtime errors. Sleeping does not release the terminal,
so it is meant for short pauses and animation-like output, not long waits in an
interactive program.

`sin`, `cos`, `tan`, `log`, and `exp` accept a finite number and return a finite
`float`; values with no finite result, such as `log(0)` or `exp(1000)`, are
friendly runtime errors. `clamp(value, low, high)` needs `low <= high`, returns
an `int` when all three arguments are whole numbers, and a `float` otherwise.
`now()` reads the host clock and returns Unix seconds as a `float`; it is not
deterministic and is not for cryptographic use.

`assert(condition)` raises a friendly runtime error when `condition` is falsy.
`assert(condition, message)` uses the given text as the failure message; a
non-text message is a friendly runtime error. `assert_eq(actual, expected)`
uses ordinary value equality and reports both values when they differ. These
built-ins work in any program and are intended for `turtly test` files.

## 13. Rounding

`round(n)` rounds to the nearest whole number and returns an `int`. Exact halves
round away from zero: `round(2.5)` is 3 and `round(-2.5)` is -3.

A decimal mode can be written inside the parentheses:

```turtly
output.nl(round(52.1396[near:2]));
output.nl(round(52.1396[cut:2]));
output.nl(round(-52.1396[cut:2]));
output.nl(round(0.29[cut:2]));
```

`near` rounds to the nearest value with that many decimal places. `cut` drops
all digits after that decimal place, moving toward zero. `cut` keeps the
shortest correct decimal representation, so `0.29[cut:2]` remains `0.29` and
`2.00[cut:2]` displays as `2`. The decimal count must be a whole number from 0
to 1000. `near` and `cut` are only valid in this position inside `round(...)`.

## 14. Lists, records, and enums

### Lists

A list is a separate ordered mutable collection with 1-based indexing:

```turtly
list values = [1, 2, 3];
values.add(4);
output.nl(values[1]);
output.nl(values);
```

Rules:

- `list name = [literal];` requires a positional `[ ]` literal. Keyed
  `key: value` pairs and non-literal right sides are compile errors.
- A bare `[1, 2]` literal outside a `list` declaration remains a positional
  dictionary for 26.x compatibility. Real lists also come from `split`,
  `keys`, `values`, and `enumerate`.
- Indexes are 1-based; negative indexes count from the end. Missing or
  out-of-range indexes and non-whole-number indexes are friendly runtime errors.
- `len`, `contains`, `count`, `find`, `add`, `insert`, `remove`, `pop`, `sort`,
  `sum`, and `enumerate` work on lists as described in section 7.
- Items and nested lists are mutable unless the list is reachable from a
  `const`, which freezes it and everything reachable from it deeply.
- Iterating a list yields its items in order. Display uses `[item, item]` with
  cycle markers for cyclic references. Two lists are equal when they have equal
  items in the same order; a list never equals a positional dictionary.
- `map`, `filter`, and `reduce` are reserved for closures and currently return
  a friendly runtime error.

### Records

A record has named fields and is declared with an indented field block:

```turtly
record User:
    name
    age

let user = User("Adam", 42);
user.age = user.age + 1;
output.nl(user.name);
output.nl(user);
```

Rules:

- A record declaration needs at least one field, and field names must be
  unique.
- `User(...)` constructs a record; the argument count must match the declared
  field count, and arguments are matched in declaration order. Named arguments
  are not part of the record contract.
- `user.field` reads a field and `user.field = value` changes it, unless the
  record is reachable from a `const`; then changing any field is a friendly
  runtime error. Reading or writing an undeclared field is a friendly runtime
  error.
- A record displays as `Name(field: value, ...)`, with cycle-safe markers for
  cyclic references. Records with the same name and the same field names, order,
  and deeply equal values are equal; cycles compare safely.
- Records are mutable reference values when assigned and passed as arguments.
  They are not classes: there are no methods, inheritance, or dynamic dispatch.
  Iterating a record is not supported.

### Enums

An enum defines named alternatives:

```turtly
enum Result:
    ok
    error

let answer = Result.ok;
match answer:
    case Result.ok:
        output.nl("ok");
    case Result.error:
        output.nl("error");
```

Rules:

- An enum declaration needs at least one case, and case names must be unique.
- Cases are namespaced under the enum, as in `Result.ok` and `Result.error`.
  Enum values may also be written with empty parentheses, such as `Result.ok()`.
- An enum value is an opaque value, not a dictionary or integer. Two enum
  values are equal only when both enum name and case match. Enum values display
  as `Result.ok`.
- `match` supports enum patterns such as `case Result.ok:`. A match with no
  matching case and no `case _:` does nothing; enum matches are not checked for
  exhaustiveness.
- Enum values are immutable; `const` freezing does not change them.

## 15. Modules, function values, and try/catch

### Modules

A file imports a module with `import "relative/path.trtl";`. The path is
resolved against the importing file. Absolute paths are compile errors. A
module is loaded once by canonical path. Missing modules, unreadable modules,
repeated imports, and circular imports are compile errors.

A module exports top-level functions explicitly:

```text
export func double(value):
    return value * 2;
```

The importing file calls the exported function by name:

```text
import "lib/math.trtl";
output.nl(double(4));
```

Only `export func` declarations are exported. Module variables, records, enums,
and non-exported functions are not available to importers. Module namespaces
and package registries are not part of this milestone. `turtly run` and
`turtly check` load modules relative to the program file; compiling a string
without a source path does not load modules.

### Function values

Top-level functions are first-class values. Assign them, pass them, store them,
and call them through a variable or dictionary entry:

```turtly
func double(value):
    return value * 2;

let operation = double;
output.nl(operation(4));
```

Dynamic calls support positional arguments only. Nested functions and lexical
captures are not implemented.

### Try/catch

```turtly
try:
    output.nl(10 / 0);
catch error:
    output.nl(error["message"]);
```

The catch name is a keyed dictionary with text keys `message`, `line`, `kind`,
and `stack`. `line` is an `int`, and `message`, `kind`, and `stack` are text.
Catchable failures are runtime and host failures. Lexer, parser, compile, and
unresolved-name errors cannot be caught. `stop` is not a catchable failure.
Execution resumes after the catch block.

## 16. Errors

Lexer, parser, compiler, runtime, I/O, and usage errors use one friendly error
type. A language error records its kind, line number, message, and source line.
The displayed form starts with `Oops!` and includes the line and source text.
Errors never expose Rust backtraces or internal panics.

Compilation rejects unknown variables, unknown functions, wrong argument
counts, invalid assignment targets, unknown methods, and break or continue
outside loops. Runtime rejects type mismatches, division by zero, out-of-range
indexes, missing keys or fields, exceeded limits, and host I/O failures.

## 17. Limits

- Maximum parser nesting: 400.
- Maximum nested function calls: 1000.
- Maximum dictionary items: 10,000,000.
- Maximum list items: 10,000,000.
- Maximum text repetition result: 64 MiB.
- Maximum file read: 64 MiB.
- Maximum rounding precision: 1000.
- Maximum arguments to `output` or `output.nl`: 255.
- Maximum display depth: 64; maximum equality depth: 256.
- Maximum runtime error stack frames shown: 20.

Limits produce friendly errors, not aborts.

## 18. Execution model

A program is lexed to tokens, parsed to an abstract syntax tree, compiled to
bytecode, and executed by the virtual machine. Imported modules are loaded at
compile time and their exported functions are compiled with the program. The VM
uses a value stack, heap-allocated frames for function calls, and
superinstructions for common sequences. It does not walk the syntax tree and
does not use Rust recursion to execute Turtly calls.

All program output, input prompts, suppressed-error reporting, and path file
operations go through the `Host` trait. The VM itself has no direct terminal or
filesystem access.

## 19. Worked example

```turtly
func fibonacci(n):
    if n < 2:
        return n;
    return fibonacci(n - 1) + fibonacci(n - 2);

list results = [];
for i in range(0, 9):
    results.add(fibonacci(i));

output.nl("First ten Fibonacci numbers:");
output.nl(results);
output.nl("Rounded: " + round(3.14159[near:2]));
```


## 20. Developer tooling

The command line tools are specified in [documentation.md](../documentation.md).
This section records the contracts they share with the language.

- `turtly check` compiles without running. `--json` prints one object with
  `ok`, `file`, `instructions`, and `errors`; each error has `line`, `column`,
  `message`, and `source`.
- `turtly test` discovers zero-argument top-level functions whose names start
  with `test_`. Each test runs in a fresh VM after the file's top-level
  statements are re-run. `before_each()` and `after_each()` run around each
  test when present, and `--filter` selects tests by name substring. Test
  assertions use the `assert` and `assert_eq` built-ins. Coverage counts
  executed bytecode instructions per file, not branches.
- `turtly lint` reports diagnostics with a stable rule name and severity.
  Compile errors short-circuit the file as `compile-error`. Warning rules are
  `unused-variable`, `unused-parameter`, `unused-function`, `unused-type`,
  `unused-import`, `unused-global`, `unreachable-code`, `empty-block`, and
  `self-assignment`. Names beginning with `_` are exempt from unused-name
  rules. Only `unused-import` is fixable, by removing that import line under
  `--fix`. Linting a folder skips hidden entries, `target`, and symbolic links.
- `turtly lint --json` prints one object with `ok`, `fixed`, `warnings`,
  `errors`, and `files`; each file has `file` and `diagnostics`, and each
  diagnostic has `rule`, `severity`, `line`, `column`, `message`, and
  `fixable`.
- `turtly lsp` speaks LSP over stdio. It publishes compile and lint
  diagnostics on document open/change/save and clears them on close, and
  answers completion, hover, signatureHelp, definition, references,
  prepareRename, rename, documentSymbol, documentHighlight, foldingRange,
  formatting, and codeAction. Positions use zero-based lines and UTF-16 code
  units. Formatting only trims trailing whitespace outside strings/comments and
  ensures a final newline; references, highlights, rename, and formatting
  cover the current document. Unknown requests use JSON-RPC error `-32601` and
  invalid or unopened-document requests use `-32602`. The server exits `0`
  after `shutdown` then `exit`, and `1` otherwise. Only `--stdio` is accepted;
  other options are usage errors.
- `turtly dap` speaks the Debug Adapter Protocol over stdio with
  `Content-Length` framing. It supports `initialize`, `launch` (`program`,
  optional `cwd` for a relative program path, and optional `stopOnEntry`),
  `setBreakpoints`, `setExceptionBreakpoints`, `configurationDone`, `threads`,
  `continue`, `next`, `stepIn`, `stepOut`, `pause`, `terminate`, `disconnect`,
  `stackTrace`, `scopes`, `variables`, `evaluate`, and `source`. It runs one
  thread named `main`; scopes expose `Locals` and `Globals`; container values
  expand lists, dictionaries, and records; `evaluate` runs an expression in the
  paused frame. Stdout and stderr become `output` events. Runtime failures
  emit stderr output, `exited` with code `1`, and `terminated`; success emits
  `exited` with code `0` and `terminated`. `attach` and unsupported requests
  return a failed response. Only `--stdio` is accepted.
- `turtly-lsp` and `turtly-dap` are standalone binaries that call the same
  command handlers as `turtly lsp` and `turtly dap`.
- `turtly new <folder> [--template console|library|app|game]` scaffolds the
  selected template, defaulting to `console`. Each template writes
  `turtly.toml`, `README.md`, `main.trtl`, and its template files; `library`,
  `app`, and `game` include `tests/` files runnable with `turtly test .`.
  Unknown templates, missing values, and non-empty folders fail with exit code
  `2`.
- `turtly completions <bash|zsh|fish|powershell>` writes a completion script
  for the named shell to stdout. `turtly man` writes a roff man page to stdout.
  Unknown shells, options, or extra arguments are usage errors.
- `turtly repl` evaluates statements and expressions in a persistent session
  with `_` holding the last expression value. History is stored under the
  user's data folder. Programs that call `input()` need `turtly run`.
- All tools return exit code `0` on success, `1` on a language, test, or lint
  failure, and `2` on a command-line usage error.
