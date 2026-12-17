# Learn Turtly

This is a step-by-step course for people who have never programmed before. You
will start with one line of output and finish with a small quiz program that
reads input, stores data, makes decisions, and keeps score.

Each chapter teaches one idea, shows a complete program, and ends with something
to try. Type the examples instead of copying them when you can. Changing a
program and seeing what happens is the fastest way to learn.

Every Turtly example in this file is compiled, run, and checked for output by
the repository tests. If an example is wrong, the project's tests fail.

You need Turtly installed before chapter 1. Download the installer from
the latest release, then open a terminal and check:

```sh
turtly --version
```

You should see a version starting with `26.51`. The exact language rules live
in [docs/spec.md](docs/spec.md). The command line, editor, export, and Rust API
are in [documentation.md](documentation.md).

## Contents

1. [Your first program](#1-your-first-program)
2. [Values and variables](#2-values-and-variables)
3. [Numbers](#3-numbers)
4. [Text](#4-text)
5. [Making decisions](#5-making-decisions)
6. [Repeating work](#6-repeating-work)
7. [Lists with dictionaries](#7-lists-with-dictionaries)
8. [Named data with keyed dictionaries](#8-named-data-with-keyed-dictionaries)
9. [Lists, records, and enums](#9-lists-records-and-enums)
10. [Functions](#10-functions)
11. [Reading input](#11-reading-input)
12. [Matching choices](#12-matching-choices)
13. [Handling mistakes](#13-handling-mistakes)
14. [Paths and files](#14-paths-and-files)
15. [Modules](#15-modules)
16. [A complete program](#16-a-complete-program)
17. [Where to go next](#17-where-to-go-next)

## 1. Your first program

Make a folder for this course and open it in a terminal:

```sh
mkdir turtly-course
cd turtly-course
```

Create a file called `hello.trtl` with one line:

```turtly
output.nl("Hello, world!");
```

Run it:

```sh
turtly run hello.trtl
```

The terminal prints:

```text
Hello, world!
```

`output.nl` is a **function**: a named action you can ask Turtly to perform.
The parentheses hold the information the function needs. Here that information
is the text `"Hello, world!"`. The semicolon marks the end of the instruction.

The `nl` part means "new line". Compare these two programs:

```turtly
output("Hello, ");
output.nl("Turtly!");
```

This prints `Hello, Turtly!` on one line. `output` writes without moving to the
next line, and `output.nl` writes and then starts a new line.

Text must be inside quotes. You can use single or double quotes, but the same
quote must close the text:

```turtly
output.nl('Turtly likes single quotes.');
output.nl("Turtly also likes double quotes.");
```

**Try it.** Print your own name on one line and a greeting on the next. Then
change `output.nl` to `output` and see how the output moves.

If you make a mistake, Turtly explains it with an `Oops!` message that names the
line and shows the source. That is normal. Read the message, fix the line, and
run again.

## 2. Values and variables

A **variable** is a name that holds a value. Declare one with `let`:

```turtly
let name = "Turtly";
let year = 2026;
let pi = 3.14;
let is_fun = true;
let nothing = null;

output.nl(name);
output.nl(year);
output.nl(pi);
output.nl(is_fun);
output.nl(nothing);
```

The values are:

- **text**, inside quotes;
- **int**, a whole number such as `2026`;
- **float**, a decimal number such as `3.14`;
- **bool**, either `true` or `false`;
- **null**, a deliberate empty value.

You can change a variable by declaring it again with a new value:

```turtly
let score = 10;
output.nl("Start:", score);

let score = 25;
output.nl("Now:", score);
output.nl("As text: " + str(score));
```

`str` turns a value into text so it can be joined with other text using `+`.
Joining text is called **concatenation**.

Shortcut assignments update a number without repeating its name:

```turtly
let lives = 3;
let lives -= 1;
let lives *= 2;
output.nl("Lives left:", lives);
```

A **constant** is a name that cannot change. Use `const` when a value should
stay fixed:

```turtly
const GREETING = "Hello";
output.nl(GREETING + ", Turtly!");
```

Names may contain letters, digits, and underscores, but cannot start with a
digit. Names are case-sensitive, so `score` and `Score` are different. Words
such as `let`, `const`, `if`, `for`, and `func` are reserved and cannot be used
as variable names.

Turtly comments begin and end with two slashes, like `// a note //`. The
computer ignores them. The examples in this course leave comments out so every
line can be tested.

**Try it.** Make variables for your name, age, and favourite colour, then print
one sentence using all three. Use `str` when you join a number to text.

## 3. Numbers

Turtly has whole numbers (`int`) and decimal numbers (`float`). The usual
operators work:

| Operator | Meaning |
| --- | --- |
| `+` | add |
| `-` | subtract |
| `*` | multiply |
| `/` | divide, always producing a decimal |
| `~/` | divide and round down to a whole number |
| `%` | remainder after whole division |
| `**` | power |

```turtly
let apples = 7;
let people = 2;

output.nl("Apples each:", apples ~/ people);
output.nl("Left over:", apples % people);
output.nl("Exact share:", apples / people);
```

Because `7 / 2` uses ordinary division, the exact share is `3.5`. The `~/`
operator throws away the fraction and gives `3`. The `%` operator gives the
remainder, `1`.

Multiplication and division happen before addition and subtraction. Use
parentheses when you want a different order:

```turtly
output.nl(2 + 3 * 4);
output.nl((2 + 3) * 4);
output.nl(2 ** 5);
output.nl(10 - 4 - 3);
```

The first line is `14`, the second is `20`, the third is `32`, and the fourth is
`3` because subtraction works from left to right.

Convert between number types with `int` and `float`. `int` drops the decimal
part toward zero:

```turtly
output.nl(int(3.9));
output.nl(int(-3.9));
output.nl(float(2));
output.nl(abs(-7));
```

`abs` gives the distance from zero, so `abs(-7)` is `7`.

`round` rounds to the nearest whole number. You can also choose a number of
decimal places with `near` or `cut`:

```turtly
output.nl(round(3.14159));
output.nl(round(3.14159[near:2]));
output.nl(round(3.14159[cut:2]));
```

`near:2` rounds to two decimal places. `cut:2` simply drops the digits after
the second decimal place. The precision must be a whole number from 0 to 1000.

Dividing by zero and overflowing a whole number produce friendly errors, not a
crash. If a whole-number answer is too large, Turtly suggests using `float(...)`.

**Try it.** Convert 20 degrees Celsius to Fahrenheit. The formula is
`celsius * 9 / 5 + 32`. Print the answer with a label.

## 4. Text

Text is joined with `+`, and `len` counts its characters:

```turtly
let first = "Turtly";
let second = "learns text";

output.nl(first + " " + second);
output.nl("Length:", len(first));
```

Text has methods. A **method** is a function that belongs to a value; write a
dot, the method name, and parentheses:

```turtly
output.nl("turtly".cap());
output.nl("hello world".caps());
output.nl("Quiet".up());
output.nl("LOUD".low());
```

- `cap()` makes the first character uppercase and the rest lowercase.
- `caps()` makes the first letter of every word uppercase.
- `up()` makes every character uppercase.
- `low()` makes every character lowercase.

Search methods answer questions about text:

```turtly
output.nl("banana".count("an"));
output.nl("banana".find("na"));
output.nl("hello world".contains("world"));
```

`count` returns how many non-overlapping matches it finds. `find` returns the
1-based position of the first match, or `-1` when the text is not there.
`contains` returns `true` or `false`. Positions start at 1 in Turtly, not 0.

Text methods return new text. They never change the original value.

**Try it.** Store a sentence in a variable. Print it in uppercase, print its
length, and count how many times a letter appears.

## 5. Making decisions

Use `if`, `elif`, and `else` to choose which block runs. The colon starts the
block, and the indented lines belong to it:

```turtly
let temperature = 22;

if temperature > 25:
    output.nl("Wear shorts.");
elif temperature >= 15:
    output.nl("A light jacket is fine.");
else:
    output.nl("Wear a coat.");
```

Only one branch runs. Turtly checks the first condition, then the next, and
finally falls back to `else`.

Comparison operators are `==` (equal), `!=` (not equal), `<`, `<=`, `>`, and
`>=`. A single `=` is for declaring a variable; `==` is for comparing values.

Combine conditions with `and`, `or`, and `not`:

```turtly
let age = 14;
let has_ticket = true;

if has_ticket and age >= 13:
    output.nl("You may enter.");
else:
    output.nl("Sorry, not this time.");
```

Conditions use **truthiness**. These values are false: `false`, `null`, zero,
empty text, an empty path, an empty dictionary, an empty list, and an empty
range. Everything else is true.
That makes checks for empty text easy:

```turtly
let username = "";

if not username:
    output.nl("Please choose a name.");
else:
    output.nl("Welcome, " + username + ".");
```

Turtly does not allow chained comparisons such as `1 < 2 < 3`. Write
`1 < 2 and 2 < 3` instead.

**Try it.** Write a grade program. Use `90` or more for an A, `80` or more for a
B, `70` or more for a C, and anything else for "keep practising". Test it with
several scores.

## 6. Repeating work

A `while` loop repeats while its condition is true:

```turtly
let count = 1;

while count <= 3:
    output.nl("Count", count);
    let count += 1;
```

The variable must change inside the loop, or the loop never ends. Here
`let count += 1` moves the count toward the stopping point.

A `for` loop visits each value in a range, dictionary, or text:

```turtly
for number in range(1, 5):
    output.nl(number);
```

`range(1, 5)` includes both ends, so this prints `1`, `2`, `3`, `4`, and `5`.
That is different from many other languages, which stop before the second
number. Keep the difference in mind.

Use `break` to leave a loop early and `continue` to skip the rest of the current
turn:

```turtly
for number in range(1, 10):
    if number == 3:
        continue;
    if number == 6:
        break;
    output.nl(number);
```

This prints `1`, `2`, `4`, and `5`. The number `3` is skipped, and the loop
stops when it reaches `6`.

Text can be looped over one character at a time:

```turtly
for letter in "Turtly":
    output(letter, " ");
output.nl();
```

`pass` does nothing and is useful when a block needs a body. `stop;` ends the
whole program immediately, even from inside a function.

**Try it.** Print the numbers from 1 to 20. Replace multiples of 3 with `Fizz`,
multiples of 5 with `Buzz`, and multiples of both with `FizzBuzz`. This is a
classic exercise called FizzBuzz.

## 7. Lists with dictionaries

Turtly uses dictionaries for positional and keyed collections. A **positional
dictionary** is written with square brackets and works like an ordered list
(Chapter 9 introduces the dedicated `list` type):

```turtly
dict fruits = ["apple", "banana", "cherry"];

output.nl(fruits);
output.nl(fruits[1]);
output.nl(fruits[-1]);
```

Positions start at 1. `fruits[1]` is `apple`, and `fruits[-1]` is the last item,
`cherry`. Reading position `0` or a position past the end is a friendly error.

Dictionaries can grow and shrink:

```turtly
dict fruits = ["apple", "banana", "cherry"];
fruits.add("date");
fruits.remove(2);

output.nl(fruits);
output.nl("Count:", fruits.len());
output.nl("Has apple?", fruits.contains("apple"));
output.nl("Position of cherry:", fruits.find("cherry"));
```

`add` appends one value. `remove(2)` removes the item at position 2, which was
`banana`. `len` counts the items, `contains` checks for a value, and `find`
returns its 1-based position or `-1`.

Use `for` to visit every item:

```turtly
dict scores = [10, 20, 30];

for score in scores:
    output.nl(score);
```

Items can be dictionaries themselves:

```turtly
dict grid = [[1, 2], [3, 4]];

output.nl(grid[1][2]);
output.nl(grid[-1][-1]);
```

The first lookup finds the first row, then its second item. The second lookup
uses negative positions from the end.

**Try it.** Make a shopping list with four items. Add one item, remove one item,
and print the list and its length.

## 8. Named data with keyed dictionaries

A keyed dictionary pairs a key with a value using `key: value`. Read and write
entries with the key in square brackets:

```turtly
dict scores = ["Ada": 10, "Grace": 12];

scores["Linus"] = 9;
scores["Ada"] = 11;

output.nl("Ada:", scores["Ada"]);
output.nl("Linus:", scores["Linus"]);
```

Writing a new key adds it. Writing an existing key updates it. Reading a missing
key is a friendly runtime error, so check with `in` when a key might be absent:

```turtly
dict scores = ["Ada": 10, "Grace": 12];

if "Grace" in scores:
    output.nl("Grace has a score.");
else:
    output.nl("Grace is missing.");
```

Iterating a keyed dictionary gives its keys:

```turtly
dict scores = ["Ada": 10, "Grace": 12, "Linus": 9];

for name in scores:
    output.nl(name + ": " + str(scores[name]));
```

Values can be dictionaries too:

```turtly
dict person = ["name": "Ada", "skills": ["math", "programming"]];

output.nl(person["name"]);
output.nl(person["skills"][1]);
```

A dictionary literal is either all positional or all keyed. Do not mix the two
shapes in one literal. Two keyed dictionaries are equal when they have the same
keys and values, even if the entries were written in a different order.

**Try it.** Build a phone book with three names and numbers. Add one entry,
update one entry, and print each name with its number.

## 9. Lists, records, and enums

Use `list` for ordered mutable values:

```turtly
list scores = [10, 20, 30];
scores.add(40);
scores.sort();
output.nl(scores[1]);
output.nl(scores.len());
output.nl(scores.sum());
```

Lists use 1-based indexes and provide `add`, `insert`, `remove`, `pop`, `sort`,
`sum`, `contains`, `count`, `find`, and `enumerate`. `sort` accepts only numbers
or only text, and `sum` accepts only numbers. A bare `[1, 2]` literal remains a
positional dictionary; `list` creates the separate list type.

Use `record` for named fields:

```turtly
record User:
    name
    age

let user = User("Adam", 42);
user.age = user.age + 1;
output.nl(user.name);
output.nl(user.age);
```

A record constructor takes positional values in field order; named
`name = value` arguments are rejected. Fields are read and changed with dot
syntax, and `const` deeply freezes reachable lists and records.

Use `enum` for named alternatives:

```turtly
enum Result:
    ok
    error

let result = Result.ok;
match result:
    case Result.ok:
        output.nl("ok");
    case Result.error:
        output.nl("error");
```

Enum cases are namespaced under the enum, as in `Result.ok`, and `match`
supports enum patterns such as `case Result.ok:`. Records and enums are not
classes; enums are immutable values.

A keyed dictionary still uses `dict` and `"key": value` pairs. On keyed
dictionaries, `keys()` and `values()` return lists.

## 10. Functions

A **function** packages a piece of work under a name. Declare it with `func`,
then call it by name:

```turtly
func greet(person, punct="!"):
    return "Hello, " + person + punct;

output.nl(greet("Turtly"));
output.nl(greet("Turtly", "?"));
output.nl(greet(person="Turtly", punct="."));
```

`person` and `punct` are **parameters**. `punct` has a default value, so it can
be left out. Arguments can be positional or named. Named arguments must match
the parameter names exactly.

Functions can return the result of a calculation:

```turtly
func rectangle_area(width, height):
    return width * height;

output.nl(rectangle_area(3, 4));
output.nl(rectangle_area(5, 2));
```

A function without a `return` value, or a bare `return;`, produces `null`.

A function can call itself. This is **recursion**, and it needs a stopping
condition:

```turtly
func factorial(n):
    if n <= 1:
        return 1;
    return n * factorial(n - 1);

output.nl(factorial(5));
```

Variables declared inside a function are local. A local disappears when the
function returns. A function can read a global, but changing an existing global
with a shortcut needs a `global` statement:

```turtly
let score = 1;

func bump():
    global score
    let score += 1;

bump();
output.nl(score);
```

Functions are declared at the top level, and they can be called before their
declaration. Top-level functions are first-class values: assign a function to a
variable, store it in a dictionary, pass it to another function, or call it
through the variable:

```turtly
func double(value):
    return value * 2;

let operation = double;
output.nl(operation(4));
```

Named arguments are not supported when calling a function value. Nested
functions and captured variables are not implemented yet.

**Try it.** Write a function that takes minutes and returns a sentence with the
hours and minutes. For example, 135 minutes is 2 hours and 15 minutes.

## 11. Reading input

`input` writes an optional prompt, reads one line from the user, and returns it
as text:

```turtly
let name = input("What is your name? ");

output.nl("Hello, " + name + "!");
```

Because input is always text, convert it before doing number work:

```turtly
let name = input("Name? ");
let age = int(input("Age? "));

output.nl(name + " is " + str(age) + " years old.");
```

If the user types something that is not a whole number, `int` gives a friendly
error. `float` does the same for decimal input.

At the end of input, `input` raises a friendly runtime error instead of hanging.
An exported app can also be denied input permission.

**Try it.** Ask for a first name and a last name, then print the full name in
uppercase. Remember that each `input` call reads one line.

## 12. Matching choices

`match` compares one value with a series of cases. It is a clean alternative to
a long `if`/`elif` chain:

```turtly
dict commands = ["start", "stop", "dance"];

for command in commands:
    match command:
        case "start":
            output.nl("Starting...");
        case "stop", "quit":
            output.nl("Stopping...");
        case _:
            output.nl("Unknown command: " + command);
```

A case can list several values separated by commas. `case _:` matches anything
and must come last. Cases do not fall through: once a case matches, its block
runs and the match ends. If no case matches and there is no `_`, nothing
happens.

**Try it.** Make a menu with cases for `help`, `about`, and `quit`. Print a
different message for each, and a fallback for anything else.

## 13. Handling mistakes

Turtly reports problems with a friendly `Oops!` message. A compile error means
the program cannot start. A runtime error means a statement failed while the
program was running. Both messages include the line number and the source text.

`turtly check` looks for compile errors without running the program:

```sh
turtly check hello.trtl
```

Some runtime failures can be contained with `suppress`:

```turtly
suppress:
    output.nl(10 / 0);
    output.nl("After the bad line");

output.nl("The program continues.");
```

The failing statement is abandoned, and the next statement in the block runs.
For a catchable runtime or host failure that you want to inspect, use `try/catch`:

```turtly
try:
    output.nl(10 / 0);
catch error:
    output.nl(error["message"]);
    output.nl(error["line"]);
```

The catch name is a dictionary with `message`, `line`, `kind`, and `stack`.
Execution resumes after the catch block. Lexer, parser, and unresolved-name
compile errors cannot be caught.

The error is hidden by default in `suppress`. Run with `--show-suppressed` to see it:

```sh
turtly run program.trtl --show-suppressed
```

A `suppress:` block can protect part of a function. This is useful when a
fallback value is acceptable:

```turtly
func safe_divide(a, b):
    suppress:
        return a / b;
    return 0;

output.nl(safe_divide(10, 2));
output.nl(safe_divide(10, 0));
```

The first call prints `5`. The second call hits division by zero, skips the
failing return, and reaches `return 0`.

`suppress` only catches runtime and unresolved-name failures. It never hides
syntax or lexer errors. Do not use it to hide a bug you do not understand; fix
the cause when you can.

**Try it.** Write a function that reads a dictionary key and returns a fallback
when the key is missing. Test it with a key that exists and one that does not.

## 14. Paths and files

A `path` value is text that has been prepared for the filesystem. Backslashes
become forward slashes, and repeated slashes collapse:

```turtly
path config = "~\\Turtly\\notes\\config.txt";

output.nl(config);
output.nl("Length:", config.len());
```

`~` means your home folder. A relative path starts from the folder where you run
the program.

File methods touch real files:

```text
path notes = "~/turtly-notes";
notes.file.create("today.txt", "hello");
output.nl(notes.list());

path today = notes + "/today.txt";
output.nl(today.read());
today.write("goodbye");
notes.file.trash("today.txt");
```

`file.create` makes a new file inside a folder and refuses to overwrite one.
`list` returns the folder's entry names in alphabetical order. `read` returns
UTF-8 text, and `write` creates or replaces a file. `file.trash` moves one
regular file to the system trash.

The folder must already exist. A path to a folder uses `file.create`,
`file.trash`, and `list`; a path to a file uses `read` and `write`.

Exported apps need the `filesystem` permission in `turtly.toml` before they can
use these methods. A denied call is a friendly error. File access is a real
permission, not a sandbox: a program with it can read and write anything your
user account can access.

The example above is marked as text because it changes files. Copy it into a
program after creating the `~/turtly-notes` folder, or adapt it to a folder you
already have.

**Try it.** Create a folder, write a short note, read it back, and move it to
the trash. Then try reading a missing file and read the error message.

## 15. Modules

A program can import a source file and call its exported top-level functions.
Paths in `import` statements are relative to the importing file:

```text
import "lib/math.trtl";
output.nl(double(4));
```

The module exports only the functions it names:

```text
export func double(value):
    return value * 2;
```

A module may be loaded once by canonical path. Missing modules, absolute import
paths, repeated imports, and circular imports are compile errors. Module
namespaces and package registries are not implemented yet.

## 16. A complete program

This quiz program combines variables, a keyed dictionary, a loop, input, a
decision, text methods, and score keeping:

```turtly
dict questions = [
    "capital of France": "paris",
    "largest planet": "jupiter"
];

let score = 0;

for question in questions:
    let answer = input(question + "? ");
    if answer.low() == questions[question]:
        output.nl("Correct!");
        let score += 1;
    else:
        output.nl("The answer is " + questions[question] + ".");

output.nl("Score: " + str(score) + " out of " + str(questions.len()));
```

Read it from top to bottom:

1. The dictionary stores each question and its answer.
2. `score` starts at zero.
3. The loop asks one question at a time.
4. `answer.low()` makes the reply lowercase so `Paris` and `paris` both match.
5. A correct answer increases the score.
6. The final line prints the total.

Run it, answer the questions, and then change it. Add a third question, change
the messages, or print a different message for a perfect score.

### Make a project

`turtly new` creates a project folder with a starter program and a
`turtly.toml` file:

```sh
turtly new quiz
cd quiz
```

Replace `main.trtl` with the quiz, then run:

```sh
turtly run main.trtl
```

`turtly.toml` describes the app when you export it:

```toml
name = "Quiz"
id = "quiz"
version = "0.1.0"
entry = "main.trtl"
permissions = ["console", "input"]
```

`console` and `input` are enough for this quiz. Add `filesystem` only when the
program uses path file methods.

To build a standalone program for your computer:

```sh
turtly export main.trtl --format app
```

The exported file contains your program and the runtime. It can be shared with
someone on the same platform. See [documentation.md](documentation.md) for ZIP,
tar.gz, AppImage, deb, rpm, and AUR exports, icons, signing, and permissions.

**Try it.** Turn the quiz into a two-player game. Ask each player the same
questions, keep two scores, and print the winner.

## 17. Where to go next

You now know enough Turtly to write useful console programs. Good next projects
are a number-guessing game, a calculator, a todo list, a text adventure, or a
small inventory tracker.

Keep these references nearby:

- [docs/spec.md](docs/spec.md) is the exact language specification.
- [documentation.md](documentation.md) covers the command line, projects,
  editor support, exports, the release manifest, and the Rust API.
- [examples](examples) contains complete programs you can run and change.
- [roadmap.md](roadmap.md) shows what is planned next.
- [docs/limitations.md](docs/limitations.md) lists what 26.51.2 does not do.

The editor extension for VS Code and VSCodium adds syntax highlighting,
snippets, completion, hover help, signature help, diagnostics, navigation,
rename, symbols, folding, and two quick fixes. Install it from Open VSX or from
the VSIX attached to a release.

Turtly 26.51.2 is a console language. The windowed app layer is a design preview
for a later release, not part of this version. Programs can import relative
modules and pass top-level functions as values, and they can use real lists,
records, and enums and catch runtime or host failures with `try/catch`. Nested
functions, lexical closures, list `map`, `filter`, and `reduce`, text indexing,
slicing, and formatting, date/time values, program arguments, environment
access, and the remaining filesystem operations are not implemented yet. The
[limitations page](docs/limitations.md) explains the full scope honestly.

The best way to keep learning is to finish a program you would actually use.
Start small, run it often, and read the error messages. They are written to help
you.
