# Milestone 1 RFC: Modules, Closures, and Recoverable Errors

Status: implemented in 26.51.2 for modules and recoverable errors; lexical
closures and capture frames are deferred.

## Goal

Add the smallest language features needed to split a program into files, pass
and store functions, capture variables, and recover from runtime failures.

## Modules

### Syntax

An entry file imports a module relative to the file that contains the import:

```text
import "math.trtl";
output.nl(double(4));
```

A module exports declarations explicitly:

```text
export func double(value):
    return value * 2;
```

Only top-level functions may be exported in the first implementation. A module
may export variables only if a future RFC revises this rule.

### Semantics

- `import` text is a relative or absolute path. Absolute paths are rejected.
- Relative paths are resolved against the importing source file.
- A module is loaded once by canonical path per program.
- A missing or unreadable module is a compile-time error.
- Circular imports are compile-time errors.
- A module with no matching export is a compile-time error.
- Imported exports have the module source names as global names in the importer.
- An imported name may conflict with a local declaration only with a compile-time
  diagnostic.
- Module syntax and package syntax do not exist in this milestone.

The CLI compiles one entry source. Module loading happens before parsing the
entry program. The entry file may also use `export`, but export only identifies
it as importable.

## Closures

Named functions become first-class values. There is no anonymous lambda syntax.

```text
func add(a, b):
    return a + b;

let operation = add;
output.nl(operation(2, 3));
```

Lexical nested-function factories are deferred until the capture-frame implementation
is stable. The first shipped closure support is named top-level functions:

```text
func double(value):
    return value * 2;

let operation = double;
output.nl(operation(4));
```

### Syntax and scope

- Named top-level functions become closure-compatible values.
- A function value may be stored in variables and positional/keyed dictionaries.
- A function value may be passed as an argument or returned from a function.
- Nested `func` declarations remain a compile-time error in this milestone.
- Lexical capture and mutable capture frames are deferred to a later implementation.
- Top-level functions remain stable function values.

## Recoverable errors

Use `try/catch`:

```text
try:
    let answer = 10 / 0;
catch error:
    output.nl(error);
```

The catch variable is a keyed dictionary containing:

- `message`: text
- `line`: whole number
- `kind`: text (`runtime` or `host`)
- `stack`: text

Example:

```text
catch error:
    output.nl(error["message"]);
    output.nl(error["line"]);
```

### Semantics

- `catch` requires an identifier.
- A catch block is scoped to the catch block.
- Catchable failures are runtime and host errors.
- Lexer, parser, and unresolved-name compile errors cannot be caught.
- `stop` is not a catchable error.
- `try/catch` does not catch process, network, or permission failures unless the
  host exposes a runtime error for an operation already in the language.
- The catch block runs once for the first catchable failure in the try block.
- Execution resumes after the catch block.
- Nested try blocks catch the innermost matching protected range.
- `throw` is not added in this milestone. Internal and host failures become
  catchable by reusing the existing runtime error path.

## Conformance

Add positive and negative tests for relative imports, absolute paths, missing
modules, circular modules, missing exports, name collisions, nested closures,
mutation, closure storage, passing closures, try/catch, nested catch, catch scope,
syntax errors in try blocks, and stop behavior.
