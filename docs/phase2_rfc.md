# Phase 2 RFC: Lists, Records, Enums, and Standard Library

Status: implemented in 26.51.2 for the subset below; deferred items are marked.

## Goal

Add ordinary data types that let a roughly 1,000-line program model values
without external libraries, while preserving 26.x programs and friendly errors.

## Lists

A list is an ordered mutable collection:

```text
list values = [1, 2, 3];
values.add(4);
output.nl(values[1]);
output.nl(values[4]);
```

A keyed dictionary remains `dict`:

```text
dict settings = ["name": "Turtly", "debug": true];
```

- `list` is not a positional `dict`; values have a separate runtime type.
- A bare `[1, 2]` literal remains a positional dictionary unless it is on the
  right side of a `list` declaration or returned by a built-in.
- Indexes remain 1-based. Negative indexes count from the end. A missing or
  out-of-range index is a friendly runtime error.
- `len(list)` returns the item count.
- `list.add(value)` appends and mutates; `insert(position, value)` inserts
  before a 1-based or negative position; `remove(position)` removes and returns
  an item; `pop()` removes and returns the final item.
- `contains(item)`, `count(item)`, and `find(item)` work on lists.
- `sort()` sorts a list containing only numbers or only text in place.
- `sum()` sums a list containing only numbers.
- `enumerate()` returns a list of two-item positional dictionaries
  `[index, value]`; dictionaries return `[key, value]`.
- `const` freezes a reachable list and everything reachable from it deeply.
- `map()`, `filter()`, and `reduce()` are reserved list methods that require
  closures. They currently return a friendly runtime error.
- Existing positional dictionary literals and methods remain valid for
  migration compatibility.

## Records

Records are named keyed structures with explicit fields:

```text
record User:
    name
    age

let user = User("Adam", 42);
output.nl(user.name);
```

Rules:

- A record declaration defines a value type and constructor. Field names must
  be unique, and records need at least one field.
- Constructor arguments are positional in declaration order. Named arguments
  are rejected.
- Fields are read and written with dot syntax unless frozen by `const`.
- Reading or writing an undeclared field is a friendly runtime error.
- Records display and compare by name, fields, and values, with cycle-safe
  handling; fields remain mutable references unless frozen.
- Records are not classes; there are no methods, inheritance, or dynamic
  dispatch, and records are not iterable.

## Enums

Enums are named alternatives:

```text
enum Result:
    ok
    error

match result:
    case Result.ok:
        output.nl("ok");
    case Result.error:
        output.nl("error");
```

Rules:

- Cases are namespaced under the enum. Case names must be unique, and enums
  need at least one case.
- Enum values are written as `Result.ok` or `Result.ok()`. They are opaque
  values, not dictionaries or integers.
- Two enum values are equal only when both enum name and case match.
- `match` supports enum patterns such as `case Result.ok:`. Exhaustiveness is
  not checked in 26.51.2; a match with no matching case and no `case _:` does
  nothing. Exhaustiveness warnings remain deferred.

## Standard library

### Text

Implemented: `split`, `join`, `trim`, `replace`, `starts_with`, and
`ends_with`.

Deferred: indexing, slicing, and formatting/interpolation.

### Collections

Implemented: list methods `sort`, `sum`, and `enumerate`; keyed-dictionary
methods `keys` and `values`; `enumerate` on lists and dictionaries. `keys()` and
`values()` require a keyed dictionary, and positional dictionaries use
positions instead.

Deferred: list `map`, `filter`, and `reduce` until lexical closures and nested
functions ship. Keep dictionary APIs compatible.

### Numbers

Implemented: `sin`, `cos`, `tan`, `log`, `exp`, `clamp`, and `now`. `now()`
returns Unix seconds as a `float` and is not for cryptographic use.

Deferred: numeric constants, formatting, and safe conversion rules. No big
integers or arbitrary decimals are guaranteed in 26.51.2.

### Date/time

Deferred: date/time values and methods. Program arguments and environment
access remain explicit host features and need permission review.

### Filesystem

Deferred: append, mkdir, rename, copy, permanent delete, and metadata as
separate permission-gated operations with friendly errors.

## Conformance

Implemented tests cover list mutation, iteration, and indexing; dict/list
migration compatibility; record field reads, writes, and errors; enum values
and match patterns; text methods; collection methods; numeric functions;
cycle-safe display and equality; and deep `const` freezing.

Deferred conformance coverage follows the deferred features above, including
enum exhaustiveness, closures, list `map`/`filter`/`reduce`, text indexing and
formatting, date/time, arguments, environment access, and filesystem
operations.
