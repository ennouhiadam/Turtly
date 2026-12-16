# Phase 2 RFC: Lists, Records, Enums, and Standard Library

Status: proposed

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
- Indexes remain 1-based.
- Negative indexes count from the end.
- A missing or out-of-range index is a runtime error.
- `len(list)` returns the item count.
- `list.add(value)` appends and mutates.
- `list.insert(position, value)` inserts before a 1-based position.
- `list.remove(position)` removes and returns the item.
- `list.pop()` removes and returns the final item.
- `sort()`, `map()`, `filter()`, `reduce()`, `sum()`, and `enumerate()` are
  added as list methods or built-ins according to the stdlib implementation.
- Existing positional dictionary literals and methods remain valid for migration
  compatibility.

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

- A record declaration defines a value type and constructor.
- Fields are read/write unless frozen by `const`.
- Unknown or missing fields are compile/runtime errors according to declaration
  knowledge.
- Records are value-like for display and equality but reference mutable fields.
- Records are not classes; no methods, inheritance, or dynamic dispatch.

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

- Cases are namespaced under the enum.
- `match` must warn or reject missing enum cases when it can prove an enum value.
- Enums are values, not dictionaries or integers.

## Standard library

### Text

Add `indexing`, `slicing`, `split`, `join`, `trim`, `replace`, `starts_with`,
`ends_with`, and formatting/interpolation where syntax permits.

### Collections

Add list methods for `sort`, `map`, `filter`, `reduce`, `sum`, `keys`, `values`,
and `enumerate`. Keep dict APIs compatible.

### Numbers

Add safe trig, log, exp, constants, formatting, and conversion rules. No big
integers or arbitrary decimals are guaranteed in 26.51.2.

### Date/time

Add a value type or methods only after determinism and timezone rules are defined.
Program arguments and environment access remain explicit host features and need
permission review.

### Filesystem

Append, mkdir, rename, copy, permanent delete, and metadata are separate
permission-gated operations with friendly errors.

## Conformance

Tests cover list mutation/iteration/indexing, dict/list migration, record field
errors, enum exhaustiveness, text slicing/splitting, collection methods,
numeric edge cases, timezone determinism, arguments, permissions, and cleanup.
