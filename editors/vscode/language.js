'use strict';

const KEYWORDS = {
  let: {
    detail: 'keyword',
    documentation: '`let name = value;` declares a variable or updates an existing one. Inside a function it creates a local variable.'
  },
  const: {
    detail: 'keyword',
    documentation: '`const NAME = value;` declares a read-only constant. Dictionaries, lists, and records reachable from it are deeply read-only. Use `const dict` or `const path` for those literal forms.'
  },
  path: {
    detail: 'keyword',
    documentation: '`path name = "~/folder";` declares a path variable. Backslashes become `/`, repeated slashes collapse, and `~` means the home folder.'
  },
  dict: {
    detail: 'keyword',
    documentation: '`dict name = [...];` declares a positional or keyed dictionary. Use `name` directly afterwards, not `dict.name`.'
  },
  func: {
    detail: 'keyword',
    documentation: '`func name(a, b = default):` declares a function. Functions are declared at the top level and may be called before their declaration.'
  },
  if: {
    detail: 'keyword',
    documentation: '`if condition:` runs an indented block when the condition is truthy. Add `elif` and `else` branches after it.'
  },
  elif: {
    detail: 'keyword',
    documentation: '`elif condition:` checks another condition after an `if` or `elif` branch.'
  },
  else: {
    detail: 'keyword',
    documentation: '`else:` runs when the earlier `if` and `elif` conditions were false.'
  },
  while: {
    detail: 'keyword',
    documentation: '`while condition:` repeats an indented block while the condition stays truthy.'
  },
  for: {
    detail: 'keyword',
    documentation: '`for item in collection:` loops over a range, list, dictionary, or text characters. The loop variable stays in scope after the loop.'
  },
  in: {
    detail: 'keyword',
    documentation: 'Used in `for name in collection:` and as the membership test `value in collection`. `not in` is its negation.'
  },
  return: {
    detail: 'keyword',
    documentation: '`return value;` returns a value from a function. Bare `return;` returns `null`.'
  },
  break: {
    detail: 'keyword',
    documentation: '`break;` leaves the nearest `while` or `for` loop. It is a compile error outside a loop.'
  },
  continue: {
    detail: 'keyword',
    documentation: '`continue;` skips to the next iteration of the nearest loop.'
  },
  pass: {
    detail: 'keyword',
    documentation: '`pass` does nothing and fills an otherwise empty block.'
  },
  stop: {
    detail: 'keyword',
    documentation: '`stop;` ends the whole program immediately with exit code 0, even from inside a function.'
  },
  list: {
    detail: 'keyword',
    documentation: '`list name = [...];` declares an ordered mutable list. A bare `[1, 2]` literal remains a positional dictionary unless it is on the right side of a `list` declaration or returned by a built-in.'
  },
  record: {
    detail: 'keyword',
    documentation: '`record Name:` declares named fields followed by an indented field block. Construct records as `Name(value1, value2)` in field order.'
  },
  enum: {
    detail: 'keyword',
    documentation: '`enum Name:` declares named cases followed by an indented case block. Use a case as `Name.case`.'
  },
  suppress: {
    detail: 'keyword',
    documentation: 'A `suppress:` block catches runtime and unresolved-name failures in each statement. `suppress();` protects the whole enclosing function or main program.'
  },
  try: {
    detail: 'keyword',
    documentation: 'A `try:` block catches runtime and host failures in `catch name:`. It never catches lexer, parser, compile, or unresolved-name errors.'
  },
  catch: {
    detail: 'keyword',
    documentation: 'A `catch name:` block follows `try:` and receives a keyed dictionary with `message`, `line`, `kind` (`runtime` or `host`), and `stack`.'
  },
  import: {
    detail: 'keyword',
    documentation: '`import "relative/module.trtl";` loads one module relative to the importing file.'
  },
  export: {
    detail: 'keyword',
    documentation: '`export func name(...):` makes a top-level function available to importing files.'
  },
  global: {
    detail: 'keyword',
    documentation: '`global name` on its own line inside a function lets a shortcut assignment such as `let name += 1;` change an existing global.'
  },
  and: {
    detail: 'keyword',
    documentation: '`and` short-circuits and returns one of its operands. The result is the right operand only when the left one is truthy.'
  },
  or: {
    detail: 'keyword',
    documentation: '`or` short-circuits and returns one of its operands. The result is the right operand only when the left one is falsey.'
  },
  not: {
    detail: 'keyword',
    documentation: '`not value` flips truthiness; `not in` tests that a value is absent from a collection or text.'
  },
  null: {
    detail: 'keyword',
    documentation: '`null` is the deliberate empty value. It is falsey and displays as `null`.'
  },
  true: {
    detail: 'keyword',
    documentation: '`true` is a boolean value. `true` and `false` are accepted in any letter case.'
  },
  false: {
    detail: 'keyword',
    documentation: '`false` is a boolean value. `true` and `false` are accepted in any letter case.'
  },
  match: {
    detail: 'keyword',
    documentation: '`match value:` compares a value against `case` branches using `==`, including enum patterns such as `case Result.ok:`. `match` is a soft keyword and can still be a variable name.'
  },
  case: {
    detail: 'keyword',
    documentation: '`case value:` starts one branch of a `match` block. `case _:` matches every value and must come last.'
  }
};

const FUTURE_KEYWORDS = ['class', 'id', 'page', 'window', 'icon', 'set', 'enable', 'disable', 'tab', 'name', 'button', 'dropdown', 'image', 'upload', 'video', 'yield'];

const BUILTINS = {
  'output': {
    signature: 'output(...values)',
    parameters: [{ label: '...values', documentation: 'Zero or more values to display, separated by spaces.' }],
    documentation: 'Writes displayed values separated by spaces without a newline. Up to 255 arguments.'
  },
  'output.nl': {
    signature: 'output.nl(...values)',
    parameters: [{ label: '...values', documentation: 'Zero or more values to display, separated by spaces.' }],
    documentation: 'Writes displayed values separated by spaces, then a newline. Up to 255 arguments.'
  },
  input: {
    signature: 'input(prompt?)',
    parameters: [{ label: 'prompt?', documentation: 'Optional text written before waiting for a line.' }],
    documentation: 'Writes an optional prompt, reads one line from the host, and removes the line ending. Needs the host input ability.'
  },
  len: {
    signature: 'len(value)',
    parameters: [{ label: 'value', documentation: 'Text, path, list, dictionary, or range.' }],
    documentation: 'Returns the character count, item count, or range size as an `int`. Same as `value.len()`.'
  },
  str: {
    signature: 'str(value)',
    parameters: [{ label: 'value', documentation: 'Any value.' }],
    documentation: 'Returns the displayed form of a value as text. Same as `text(value)`.'
  },
  int: {
    signature: 'int(value)',
    parameters: [{ label: 'value', documentation: 'A number or a whole-number text string.' }],
    documentation: 'Converts to a whole number, truncating decimals toward zero.'
  },
  float: {
    signature: 'float(value)',
    parameters: [{ label: 'value', documentation: 'A number or decimal text.' }],
    documentation: 'Converts to a decimal number. `flt(value)` is an alias.'
  },
  flt: {
    signature: 'flt(value)',
    parameters: [{ label: 'value', documentation: 'A number or decimal text.' }],
    documentation: 'Alias for `float(value)`.'
  },
  bool: {
    signature: 'bool(value)',
    parameters: [{ label: 'value', documentation: 'Any value.' }],
    documentation: 'Converts using truthiness rules. `boolean(value)` is an alias. Empty text, an empty path, an empty list or dictionary, an empty range, `0`, `0.0`, `null`, and `false` are false.'
  },
  boolean: {
    signature: 'boolean(value)',
    parameters: [{ label: 'value', documentation: 'Any value.' }],
    documentation: 'Alias for `bool(value)`.'
  },
  abs: {
    signature: 'abs(n)',
    parameters: [{ label: 'n', documentation: 'A number.' }],
    documentation: 'Returns the absolute value while keeping the number type.'
  },
  floor: {
    signature: 'floor(n)',
    parameters: [{ label: 'n', documentation: 'A number.' }],
    documentation: 'Returns the largest whole number at or below `n` as an `int`.'
  },
  ceil: {
    signature: 'ceil(n)',
    parameters: [{ label: 'n', documentation: 'A number.' }],
    documentation: 'Returns the smallest whole number at or above `n` as an `int`.'
  },
  sqrt: {
    signature: 'sqrt(n)',
    parameters: [{ label: 'n', documentation: 'A non-negative number.' }],
    documentation: 'Returns the square root as a decimal number.'
  },
  min: {
    signature: 'min(a, b)',
    parameters: [
      { label: 'a', documentation: 'First number.' },
      { label: 'b', documentation: 'Second number.' }
    ],
    documentation: 'Returns the smaller of two numbers.'
  },
  max: {
    signature: 'max(a, b)',
    parameters: [
      { label: 'a', documentation: 'First number.' },
      { label: 'b', documentation: 'Second number.' }
    ],
    documentation: 'Returns the larger of two numbers.'
  },
  range: {
    signature: 'range(start, stop)',
    parameters: [
      { label: 'start', documentation: 'First whole number.' },
      { label: 'stop', documentation: 'Last whole number, included.' }
    ],
    documentation: 'Returns an inclusive range for `for` loops. A stop smaller than start produces no iterations.'
  },
  round: {
    signature: 'round(value)',
    parameters: [{ label: 'value', documentation: 'A number, or `number[near:places]` / `number[cut:places]`.' }],
    documentation: 'Rounds to a whole number as an `int`. Exact halves round away from zero. Decimal modes: `round(52.1396[near:2])` and `round(52.1396[cut:2])`; places is 0 to 1000.'
  },
  random: {
    signature: 'random(value, stop?)',
    parameters: [
      { label: 'value', documentation: 'A dictionary or text in one-argument form, or the lower numeric bound.' },
      { label: 'stop?', documentation: 'The inclusive upper numeric bound, when using two arguments.' }
    ],
    documentation: 'One argument: picks a dictionary item or text character. Two arguments: picks a value between two numeric bounds, including both ends.'
  },
  sleep: {
    signature: 'sleep(seconds)',
    parameters: [{ label: 'seconds', documentation: 'A non-negative number of seconds.' }],
    documentation: 'Pauses the program for the given duration and returns `null`.'
  },
  sin: { signature: 'sin(n)', parameters: [{ label: 'n', documentation: 'An angle in radians.' }], documentation: 'Returns the sine as a decimal number. Non-finite results are friendly errors.' },
  cos: { signature: 'cos(n)', parameters: [{ label: 'n', documentation: 'An angle in radians.' }], documentation: 'Returns the cosine as a decimal number. Non-finite results are friendly errors.' },
  tan: { signature: 'tan(n)', parameters: [{ label: 'n', documentation: 'An angle in radians.' }], documentation: 'Returns the tangent as a decimal number. Non-finite results are friendly errors.' },
  log: { signature: 'log(n)', parameters: [{ label: 'n', documentation: 'A positive number.' }], documentation: 'Returns the natural logarithm as a decimal number. Non-finite results are friendly errors.' },
  exp: { signature: 'exp(n)', parameters: [{ label: 'n', documentation: 'A number.' }], documentation: 'Returns e raised to the given power as a decimal number. Non-finite results are friendly errors.' },
  clamp: { signature: 'clamp(value, low, high)', parameters: [{ label: 'value', documentation: 'The value to clamp.' }, { label: 'low', documentation: 'Minimum value.' }, { label: 'high', documentation: 'Maximum value.' }], documentation: 'Keeps value between low and high. The bounds must satisfy `low <= high`; whole-number arguments produce an `int`.' },
  now: { signature: 'now()', parameters: [], documentation: 'Returns Unix time in seconds as a decimal number. It is not for cryptographic use.' }
};

const METHODS = {
  len: {
    signature: 'len()',
    parameters: [],
    documentation: 'Returns the character count, item count, or range size as an `int`.'
  },
  contains: {
    signature: 'contains(item)',
    parameters: [{ label: 'item', documentation: 'Text piece, list or positional dictionary item, or keyed dictionary key.' }],
    documentation: 'Returns `true` when text contains a piece, a list or positional dictionary contains an equal item, or a keyed dictionary contains a key.'
  },
  cap: {
    signature: 'cap()',
    parameters: [],
    documentation: 'Returns text with the first character uppercase and the rest lowercase.'
  },
  caps: {
    signature: 'caps()',
    parameters: [],
    documentation: 'Returns text with the first letter of each word uppercase.'
  },
  up: {
    signature: 'up()',
    parameters: [],
    documentation: 'Returns text with all characters uppercase.'
  },
  low: {
    signature: 'low()',
    parameters: [],
    documentation: 'Returns text with all characters lowercase.'
  },
  count: {
    signature: 'count(item)',
    parameters: [{ label: 'item', documentation: 'Text piece, list or positional dictionary item, or keyed dictionary key.' }],
    documentation: 'Counts non-overlapping matches in text, matching items in a list or positional dictionary, or matching keys in a keyed dictionary.'
  },
  find: {
    signature: 'find(item)',
    parameters: [{ label: 'item', documentation: 'Text piece, list or positional dictionary item, or keyed dictionary key.' }],
    documentation: 'Returns the 1-based position of the first match, or `-1` when it is absent. For a keyed dictionary, the position is the key order.'
  },
  add: {
    signature: 'add(item)',
    parameters: [{ label: 'item', documentation: 'Value to append.' }],
    documentation: 'Appends one item to a list or positional dictionary and changes it in place. Keyed dictionaries use `dictionary[key] = value;`.'
  },
  remove: {
    signature: 'remove(item)',
    parameters: [{ label: 'item', documentation: '1-based or negative position, or a key for a keyed dictionary.' }],
    documentation: 'Removes one list item, positional dictionary item, or keyed entry and changes the value in place. Lists return the removed item; dictionaries return `null`.'
  },
  'file.create': {
    signature: 'file.create(name, contents?)',
    parameters: [
      { label: 'name', documentation: 'A plain file name inside the folder path.' },
      { label: 'contents?', documentation: 'Optional UTF-8 text to write immediately.' }
    ],
    documentation: 'Creates a new file inside a folder path. The name cannot contain `/` or `\\`, or be empty, `.`, or `..`. The file must not already exist. Needs the `filesystem` permission in exported apps.'
  },
  'file.trash': {
    signature: 'file.trash(name)',
    parameters: [{ label: 'name', documentation: 'A plain file name inside the folder path.' }],
    documentation: 'Moves a regular file inside a folder path to the system trash. Refuses folders and invalid names. Needs the `filesystem` permission in exported apps.'
  },
  list: {
    signature: 'list()',
    parameters: [],
    documentation: 'Lists a folder path and returns a sorted positional dictionary of entry names. Needs the `filesystem` permission in exported apps.'
  },
  write: {
    signature: 'write(contents)',
    parameters: [{ label: 'contents', documentation: 'Text to write.' }],
    documentation: 'Creates or replaces a file path with UTF-8 text. The parent folder must exist. Needs the `filesystem` permission in exported apps.'
  },
  read: {
    signature: 'read()',
    parameters: [],
    documentation: 'Reads a file path as UTF-8 text up to 64 MiB. Refuses folders. Needs the `filesystem` permission in exported apps.'
  },
  insert: { signature: 'insert(position, value)', parameters: [{ label: 'position', documentation: '1-based position, or negative to count from the end.' }, { label: 'value', documentation: 'Value to insert.' }], documentation: 'Inserts a value before a list position and changes the list in place.' },
  pop: { signature: 'pop()', parameters: [], documentation: 'Removes and returns the final list item. An empty list is a friendly error.' },
  sort: { signature: 'sort()', parameters: [], documentation: 'Sorts a list containing only numbers or only text in place. Mixed or other item types are a friendly error.' },
  sum: { signature: 'sum()', parameters: [], documentation: 'Sums a list containing only numbers and returns the number sum. Mixed types or overflow are friendly errors.' },
  keys: { signature: 'keys()', parameters: [], documentation: 'Returns a list of keys from a keyed dictionary in insertion order. Positional dictionaries reject it.' },
  values: { signature: 'values()', parameters: [], documentation: 'Returns a list of values from a keyed dictionary in insertion order. Positional dictionaries reject it.' },
  enumerate: { signature: 'enumerate()', parameters: [], documentation: 'Returns a list of two-item positional dictionaries: `[index, value]` with a 1-based index for lists and positional dictionaries, or `[key, value]` for keyed dictionaries.' },
  split: { signature: 'split(separator)', parameters: [{ label: 'separator', documentation: 'Text separator. An empty separator splits into characters.' }], documentation: 'Splits text into a list of text pieces.' },
  join: { signature: 'join(separator?)', parameters: [{ label: 'separator?', documentation: 'Optional text separator; empty by default.' }], documentation: 'Joins list items, positional dictionary values, or keyed dictionary keys into text.' },
  trim: { signature: 'trim()', parameters: [], documentation: 'Removes leading and trailing whitespace from text.' },
  replace: { signature: 'replace(old, new)', parameters: [{ label: 'old', documentation: 'Text to replace.' }, { label: 'new', documentation: 'Replacement text.' }], documentation: 'Returns text with every occurrence of old replaced by new.' },
  starts_with: { signature: 'starts_with(prefix)', parameters: [{ label: 'prefix', documentation: 'Expected beginning text.' }], documentation: 'Returns whether text starts with the text prefix.' },
  ends_with: { signature: 'ends_with(suffix)', parameters: [{ label: 'suffix', documentation: 'Expected ending text.' }], documentation: 'Returns whether text ends with the text suffix.' }
};

const FILE_METHODS = ['create', 'trash'];
const IDENT_START = /[\p{L}_]/u;
const IDENT_CONTINUE = /[\p{L}\p{N}_]/u;

function isIdentStart(ch) {
  return typeof ch === 'string' && ch.length > 0 && IDENT_START.test(ch);
}

function isIdentContinue(ch) {
  return typeof ch === 'string' && ch.length > 0 && IDENT_CONTINUE.test(ch);
}

function isValidName(name) {
  if (typeof name !== 'string' || name.length === 0) {
    return false;
  }
  const chars = Array.from(name);
  if (!isIdentStart(chars[0])) {
    return false;
  }
  return chars.slice(1).every(isIdentContinue);
}

function isReservedName(name) {
  return Object.prototype.hasOwnProperty.call(KEYWORDS, name) ||
    Object.prototype.hasOwnProperty.call(BUILTINS, name) ||
    FUTURE_KEYWORDS.includes(name) ||
    name === 'colour';
}

function maskSource(text) {
  const out = [];
  const state = { kind: 'normal', quote: null };
  for (let index = 0; index < text.length; index += 1) {
    const ch = text[index];
    const next = text[index + 1];
    if (state.kind === 'comment') {
      if (ch === '/' && next === '/') {
        out.push(' ', ' ');
        index += 1;
        state.kind = 'normal';
      } else {
        out.push(ch === '\n' ? '\n' : ' ');
      }
      continue;
    }
    if (state.kind === 'string') {
      if (ch === '\\' && index + 1 < text.length) {
        const escaped = text[index + 1];
        out.push(' ');
        out.push(escaped === '\n' ? '\n' : ' ');
        index += 1;
      } else if (ch === state.quote) {
        out.push(' ');
        state.kind = 'normal';
        state.quote = null;
      } else {
        out.push(ch === '\n' ? '\n' : ' ');
      }
      continue;
    }
    if (ch === '/' && next === '/') {
      out.push(' ', ' ');
      index += 1;
      state.kind = 'comment';
      continue;
    }
    if (ch === '"' || ch === "'") {
      out.push(' ');
      state.kind = 'string';
      state.quote = ch;
      continue;
    }
    out.push(ch);
  }
  return out.join('');
}

function lineStarts(text) {
  const starts = [0];
  for (let index = 0; index < text.length; index += 1) {
    if (text[index] === '\n') {
      starts.push(index + 1);
    }
  }
  return starts;
}

function offsetToPosition(text, offset) {
  const starts = lineStarts(text);
  let low = 0;
  let high = starts.length - 1;
  while (low < high) {
    const mid = Math.floor((low + high + 1) / 2);
    if (starts[mid] <= offset) {
      low = mid;
    } else {
      high = mid - 1;
    }
  }
  return { line: low, character: offset - starts[low] };
}

function identifierAt(masked, offset) {
  if (offset < 0 || offset > masked.length) {
    return null;
  }
  let start = offset;
  if (start === masked.length || !isIdentContinue(masked[start])) {
    if (start > 0 && isIdentContinue(masked[start - 1])) {
      start -= 1;
    } else {
      return null;
    }
  }
  while (start > 0 && isIdentContinue(masked[start - 1])) {
    start -= 1;
  }
  let end = start;
  while (end < masked.length && isIdentContinue(masked[end])) {
    end += 1;
  }
  if (start >= end || !isIdentStart(masked[start])) {
    return null;
  }
  return { value: masked.slice(start, end), start, end };
}

function splitTopLevel(text, separator) {
  const parts = [];
  let current = '';
  let depth = 0;
  for (const ch of text) {
    if (ch === '(' || ch === '[' || ch === '{') {
      depth += 1;
    } else if (ch === ')' || ch === ']' || ch === '}') {
      depth = Math.max(0, depth - 1);
    }
    if (ch === separator && depth === 0) {
      parts.push(current);
      current = '';
    } else {
      current += ch;
    }
  }
  parts.push(current);
  return parts;
}

function parseParams(text, headerLine, maskedLine, parenOpen) {
  const close = maskedLine.indexOf(')', parenOpen + 1);
  if (close === -1) {
    return [];
  }
  const lines = text.split('\n');
  const originalLine = lines[headerLine] || '';
  const innerMasked = maskedLine.slice(parenOpen + 1, close);
  const params = [];
  let offset = 0;
  for (const part of splitTopLevel(innerMasked, ',')) {
    const trimmed = part.trim();
    if (!trimmed) {
      offset += part.length + 1;
      continue;
    }
    const match = /^([\p{L}_][\p{L}\p{N}_]*)([\s\S]*)$/u.exec(trimmed);
    if (match) {
      const leading = part.indexOf(match[1]);
      const start = parenOpen + 1 + offset;
      const originalPart = originalLine.slice(start, start + part.length);
      const defaultMatch = /^[\p{L}_][\p{L}\p{N}_]*\s*=\s*([\s\S]*)$/u.exec(originalPart.trim());
      params.push({
        name: match[1],
        character: start + leading,
        default: defaultMatch ? defaultMatch[1].trim() : null,
        line: headerLine
      });
    }
    offset += part.length + 1;
  }
  return params;
}

function parseDocument(text) {
  const masked = maskSource(text);
  const lines = text.split('\n');
  const maskedLines = masked.split('\n');
  const definitions = [];
  const functions = [];

  for (let line = 0; line < maskedLines.length; line += 1) {
    const raw = maskedLines[line];
    const original = lines[line] || '';
    const leadingMatch = /^[ \t]*/.exec(raw);
    const indentText = leadingMatch ? leadingMatch[0] : '';
    const indent = indentText.replace(/\t/g, '    ').length;

    const funcMatch = /^(\s*)func\s+([\p{L}_][\p{L}\p{N}_]*)\s*\(/u.exec(raw);
    if (funcMatch) {
      const name = funcMatch[2];
      const nameCharacter = raw.indexOf(name, funcMatch[1].length);
      const parenOpen = raw.indexOf('(', nameCharacter + name.length);
      const params = parseParams(text, line, raw, parenOpen);
      const signature = original.trim().replace(/:\s*$/u, '').trim();
      const func = {
        name,
        kind: 'function',
        line,
        character: nameCharacter,
        indent,
        signature,
        params,
        endLine: line,
        children: []
      };
      functions.push(func);
      definitions.push({
        name,
        kind: 'function',
        line,
        character: nameCharacter,
        indent,
        signature,
        params,
        scope: null,
        functionIndex: functions.length - 1
      });
      for (const param of params) {
        definitions.push({
          name: param.name,
          kind: 'parameter',
          line,
          character: param.character,
          indent: indent + 4,
          signature: `parameter ${param.name}${param.default !== null ? ' = ' + param.default : ''}`,
          default: param.default,
          scope: functions.length - 1,
          functionIndex: functions.length - 1
        });
      }
      continue;
    }

    const typeMatch = /^(\s*)(record|enum)\s+([\p{L}_][\p{L}\p{N}_]*)\s*:/u.exec(raw);
    if (typeMatch) {
      const typeName = typeMatch[3];
      definitions.push({
        name: typeName,
        kind: typeMatch[2],
        line,
        character: raw.indexOf(typeName, typeMatch[1].length),
        indent,
        signature: original.trim(),
        scope: null,
        functionIndex: null
      });
      continue;
    }

    let match = /^(\s*)const\s+(dict|path)\s+([\p{L}_][\p{L}\p{N}_]*)\b/u.exec(raw);
    let kind = 'constant';
    let name = null;
    let nameCharacter = 0;
    if (match) {
      kind = match[2] === 'dict' ? 'constant dictionary' : 'constant path';
      name = match[3];
      nameCharacter = raw.indexOf(name, match[1].length);
    } else {
      match = /^(\s*)const\s+([\p{L}_][\p{L}\p{N}_]*)\b/u.exec(raw);
      if (match) {
        kind = 'constant';
        name = match[2];
        nameCharacter = raw.indexOf(name, match[1].length);
      }
    }
    if (!name) {
      match = /^(\s*)(dict|path|list)\s+([\p{L}_][\p{L}\p{N}_]*)\b/u.exec(raw);
      if (match) {
        kind = match[2] === 'dict' ? 'dictionary' : match[2] === 'path' ? 'path' : 'list';
        name = match[3];
        nameCharacter = raw.indexOf(name, match[1].length);
      }
    }
    if (!name) {
      match = /^(\s*)let\s+([\p{L}_][\p{L}\p{N}_]*)\b/u.exec(raw);
      if (match) {
        kind = 'variable';
        name = match[2];
        nameCharacter = raw.indexOf(name, match[1].length);
      }
    }
    if (!name) {
      match = /^(\s*)for\s+([\p{L}_][\p{L}\p{N}_]*)\s+in\b/u.exec(raw);
      if (match) {
        kind = 'loop variable';
        name = match[2];
        nameCharacter = raw.indexOf(name, match[1].length);
      }
    }
    if (name) {
      const definition = {
        name,
        kind,
        line,
        character: nameCharacter,
        indent,
        signature: original.trim(),
        scope: null,
        functionIndex: null
      };
      definitions.push(definition);
    }
  }

  for (let index = 0; index < functions.length; index += 1) {
    const func = functions[index];
    let endLine = func.line;
    for (let line = func.line + 1; line < maskedLines.length; line += 1) {
      const raw = maskedLines[line];
      if (!raw.trim()) {
        continue;
      }
      const leading = /^[ \t]*/.exec(raw)[0].replace(/\t/g, '    ').length;
      if (leading <= func.indent) {
        break;
      }
      endLine = line;
    }
    func.endLine = endLine;
    if (func.endLine === func.line) {
      const colon = maskedLines[func.line].indexOf(':');
      if (colon !== -1 && maskedLines[func.line].slice(colon + 1).trim()) {
        func.endLine = func.line;
      }
    }
  }

  for (const definition of definitions) {
    if (definition.kind === 'function' || definition.kind === 'parameter') {
      continue;
    }
    let functionIndex = null;
    for (let index = 0; index < functions.length; index += 1) {
      const func = functions[index];
      if (definition.line > func.line && definition.line <= func.endLine && definition.indent > func.indent) {
        if (functionIndex === null || functions[functionIndex].line < func.line) {
          functionIndex = index;
        }
      }
    }
    if (functionIndex !== null) {
      definition.scope = functionIndex;
      definition.functionIndex = functionIndex;
      const func = functions[functionIndex];
      func.children.push({
        name: definition.name,
        kind: definition.kind,
        line: definition.line,
        character: definition.character,
        detail: definition.signature,
        endLine: definition.line,
        children: []
      });
    } else {
      definition.scope = null;
    }
  }

  const topLevel = [];
  for (const definition of definitions) {
    if (definition.kind === 'parameter') {
      continue;
    }
    if (definition.kind === 'function') {
      const func = functions[definition.functionIndex];
      topLevel.push({
        name: func.name,
        kind: 'function',
        line: func.line,
        character: func.character,
        detail: func.signature,
        endLine: func.endLine,
        children: func.children.slice().sort((a, b) => a.line - b.line)
      });
    } else if (definition.scope === null) {
      topLevel.push({
        name: definition.name,
        kind: definition.kind,
        line: definition.line,
        character: definition.character,
        detail: definition.signature,
        endLine: definition.line,
        children: []
      });
    }
  }
  topLevel.sort((a, b) => a.line - b.line || a.character - b.character);
  return { masked, definitions, functions, topLevel };
}

function findEnclosingFunction(doc, line) {
  let found = -1;
  for (let index = 0; index < doc.functions.length; index += 1) {
    const func = doc.functions[index];
    if (line > func.line && line <= func.endLine) {
      if (found === -1 || doc.functions[found].line < func.line) {
        found = index;
      }
    }
  }
  return found;
}

function resolveDefinition(doc, name, line) {
  const functionIndex = findEnclosingFunction(doc, line);
  const local = doc.definitions.filter((definition) =>
    definition.name === name &&
    definition.functionIndex === functionIndex &&
    functionIndex !== null &&
    definition.kind !== 'function');
  if (local.length > 0) {
    const before = local.filter((definition) => definition.line <= line);
    return before.length > 0 ? before[before.length - 1] : local[0];
  }
  const functions = doc.definitions.filter((definition) => definition.kind === 'function' && definition.name === name);
  if (functions.length > 0) {
    return functions[0];
  }
  const globals = doc.definitions.filter((definition) => definition.scope === null && definition.kind !== 'function' && definition.name === name);
  if (globals.length > 0) {
    const before = globals.filter((definition) => definition.line <= line);
    return before.length > 0 ? before[before.length - 1] : globals[0];
  }
  return null;
}

function symbolMarkdown(definition) {
  const kind = definition.kind === 'function' ? definition.signature : `${definition.kind}: \`${definition.name}\``;
  return `\`\`\`turtly\n${kind}\n\`\`\`\n\nDefined on line ${definition.line + 1}.`;
}

function memberInfo(text, masked, wordInfo) {
  const before = masked.slice(0, wordInfo.start);
  const trimmed = before.replace(/[ \t]+$/u, '');
  if (!trimmed.endsWith('.')) {
    return null;
  }
  const chainMatch = /([\p{L}_][\p{L}\p{N}_]*(?:\.[\p{L}_][\p{L}\p{N}_]*)*)\.$/u.exec(trimmed);
  const chain = chainMatch ? chainMatch[1] : '';
  const word = wordInfo.value;
  if ((chain === 'output' || before.endsWith('output.')) && word === 'nl') {
    return { key: 'output.nl', info: BUILTINS['output.nl'], label: 'output.nl' };
  }
  if (chain === 'file' || chain.endsWith('.file')) {
    return { key: `file.${word}`, info: METHODS[`file.${word}`], label: `file.${word}` };
  }
  if (chain === 'call') {
    return null;
  }
  if (Object.prototype.hasOwnProperty.call(METHODS, word)) {
    return { key: word, info: METHODS[word], label: word };
  }
  return null;
}

function hoverAt(text, offset) {
  const doc = parseDocument(text);
  const word = identifierAt(doc.masked, offset);
  if (!word) {
    return null;
  }
  const range = { start: word.start, end: word.end };
  const member = memberInfo(text, doc.masked, word);
  if (member) {
    if (!member.info) {
      return null;
    }
    return {
      range,
      signature: member.info.signature,
      documentation: member.info.documentation
    };
  }
  const before = doc.masked.slice(0, word.start).replace(/[ \t]+$/u, '');
  if (before.endsWith('.')) {
    if (word.value === 'nl' && before.endsWith('output.')) {
      return { range, signature: BUILTINS['output.nl'].signature, documentation: BUILTINS['output.nl'].documentation };
    }
    return null;
  }
  if (Object.prototype.hasOwnProperty.call(KEYWORDS, word.value)) {
    return {
      range,
      signature: word.value,
      documentation: KEYWORDS[word.value].documentation
    };
  }
  if (Object.prototype.hasOwnProperty.call(BUILTINS, word.value)) {
    return {
      range,
      signature: BUILTINS[word.value].signature,
      documentation: BUILTINS[word.value].documentation
    };
  }
  const position = offsetToPosition(text, word.start);
  const definition = resolveDefinition(doc, word.value, position.line);
  if (definition) {
    return {
      range,
      signature: definition.kind === 'function' ? definition.signature : `${definition.kind} ${definition.name}`,
      documentation: symbolMarkdown(definition)
    };
  }
  return null;
}

function completionContext(text, offset) {
  const masked = maskSource(text);
  let start = offset;
  while (start > 0 && isIdentContinue(masked[start - 1])) {
    start -= 1;
  }
  const prefix = masked.slice(start, offset);
  const rawBefore = masked.slice(0, start);
  const before = rawBefore.replace(/[ \t]+$/u, '');
  let kind = 'general';
  if (/\.file\.$/u.test(before)) {
    kind = 'fileMember';
  } else if (/output\.$/u.test(before)) {
    kind = 'outputMember';
  } else if (/call\.$/u.test(before)) {
    kind = 'callMember';
  } else if (/\.$/u.test(before)) {
    kind = 'member';
  } else if (/(?:^|[;])\s*const\s+$/u.test(rawBefore)) {
    kind = 'afterConst';
  } else if (/(?:^|[;])\s*global\s+$/u.test(rawBefore)) {
    kind = 'afterGlobal';
  }
  return { kind, prefix, start, end: offset, masked };
}

function buildCompletion(label, kind, detail, documentation, insertText) {
  return {
    label,
    kind,
    detail,
    documentation,
    insertText: insertText === undefined ? label : insertText
  };
}

function completionsFor(text, offset) {
  const context = completionContext(text, offset);
  const doc = parseDocument(text);
  const lower = context.prefix.toLowerCase();
  const results = [];
  const seen = new Set();
  const add = (item) => {
    if (seen.has(item.label)) {
      return;
    }
    if (lower && !item.label.toLowerCase().startsWith(lower) && !item.insertText.toLowerCase().startsWith(lower)) {
      return;
    }
    seen.add(item.label);
    results.push(item);
  };

  if (context.kind === 'outputMember') {
    add(buildCompletion('nl', 'function', BUILTINS['output.nl'].signature, BUILTINS['output.nl'].documentation));
    return results.sort((a, b) => a.label.localeCompare(b.label));
  }
  if (context.kind === 'fileMember') {
    for (const name of FILE_METHODS) {
      const info = METHODS[`file.${name}`];
      add(buildCompletion(name, 'method', info.signature, info.documentation));
    }
    return results.sort((a, b) => a.label.localeCompare(b.label));
  }
  if (context.kind === 'member') {
    for (const name of Object.keys(METHODS)) {
      const info = METHODS[name];
      add(buildCompletion(name, 'method', info.signature, info.documentation));
    }
    return results.sort((a, b) => a.label.localeCompare(b.label));
  }
  if (context.kind === 'afterConst' || context.kind === 'afterGlobal') {
    if (context.kind === 'afterConst') {
      add(buildCompletion('dict', 'keyword', 'keyword', KEYWORDS.dict.documentation));
      add(buildCompletion('path', 'keyword', 'keyword', KEYWORDS.path.documentation));
    } else {
      for (const definition of doc.definitions) {
        if (definition.scope === null && definition.kind !== 'function' && definition.kind !== 'parameter') {
          add(buildCompletion(definition.name, definition.kind === 'constant' || definition.kind.startsWith('constant') ? 'constant' : 'variable', definition.kind, `Defined on line ${definition.line + 1}.`, definition.name));
        }
      }
    }
    return results.sort((a, b) => a.label.localeCompare(b.label));
  }
  if (context.kind === 'callMember') {
    for (const definition of doc.functions) {
      add(buildCompletion(definition.name, 'function', definition.signature, `Defined on line ${definition.line + 1}.`));
    }
    return results.sort((a, b) => a.label.localeCompare(b.label));
  }
  for (const name of Object.keys(KEYWORDS)) {
    add(buildCompletion(name, 'keyword', KEYWORDS[name].detail, KEYWORDS[name].documentation));
  }
  for (const name of Object.keys(BUILTINS)) {
    add(buildCompletion(name, 'function', BUILTINS[name].signature, BUILTINS[name].documentation));
  }
  const cursorLine = offsetToPosition(text, offset).line;
  const enclosing = findEnclosingFunction(doc, cursorLine);
  const activeScope = enclosing === -1 ? null : enclosing;
  for (const definition of doc.definitions) {
    if (definition.kind === 'function') {
      add(buildCompletion(definition.name, 'function', definition.signature, `Defined on line ${definition.line + 1}.`));
    } else if (definition.scope !== null && definition.scope !== undefined && definition.scope !== activeScope) {
      continue;
    } else if (definition.kind === 'parameter' || definition.kind === 'loop variable') {
      add(buildCompletion(definition.name, 'variable', definition.kind, `Defined on line ${definition.line + 1}.`));
    } else {
      const itemKind = definition.kind.startsWith('constant') ? 'constant' : 'variable';
      add(buildCompletion(definition.name, itemKind, definition.kind, `Defined on line ${definition.line + 1}.`));
    }
  }
  results.sort((a, b) => {
    const rank = { keyword: 0, function: 1, method: 2, constant: 3, variable: 4 };
    const diff = (rank[a.kind] ?? 5) - (rank[b.kind] ?? 5);
    return diff !== 0 ? diff : a.label.localeCompare(b.label);
  });
  return results;
}

function builtinParameterList(info) {
  return info.parameters.map((parameter) => ({ label: parameter.label, documentation: parameter.documentation }));
}

function callInformation(text, masked, parenIndex) {
  let index = parenIndex - 1;
  let full = '';
  while (index >= 0 && /[\p{L}\p{N}_.]/u.test(masked[index])) {
    full = masked[index] + full;
    index -= 1;
  }
  full = full.replace(/^\.+|\.+$/gu, '');
  if (!full) {
    return null;
  }
  if (full.startsWith('call.')) {
    full = full.slice(5);
  }
  return full;
}

function signatureAt(text, offset) {
  const masked = maskSource(text);
  let depthParen = 0;
  let depthBracket = 0;
  let parenIndex = -1;
  for (let index = Math.min(offset, masked.length) - 1; index >= 0; index -= 1) {
    const ch = masked[index];
    if (ch === ')') {
      depthParen += 1;
    } else if (ch === ']') {
      depthBracket += 1;
    } else if (ch === ']' && depthBracket > 0) {
      depthBracket -= 1;
    } else if (ch === '[') {
      if (depthBracket > 0) {
        depthBracket -= 1;
      }
    } else if (ch === '(') {
      if (depthParen === 0) {
        parenIndex = index;
        break;
      }
      depthParen -= 1;
    }
  }
  if (parenIndex === -1) {
    return null;
  }
  const callee = callInformation(text, masked, parenIndex);
  if (!callee) {
    return null;
  }
  const last = callee.includes('.') ? callee.slice(callee.lastIndexOf('.') + 1) : callee;
  let signature = null;
  let parameters = [];
  let documentation = '';
  let label = '';
  if (Object.prototype.hasOwnProperty.call(BUILTINS, callee)) {
    const info = BUILTINS[callee];
    label = info.signature;
    parameters = builtinParameterList(info);
    documentation = info.documentation;
  } else if (Object.prototype.hasOwnProperty.call(METHODS, callee) || Object.prototype.hasOwnProperty.call(METHODS, last) || Object.prototype.hasOwnProperty.call(METHODS, callee.split('.').slice(-2).join('.'))) {
    const info = METHODS[callee] || METHODS[last] || METHODS[callee.split('.').slice(-2).join('.')];
    label = info.signature;
    parameters = builtinParameterList(info);
    documentation = info.documentation;
  } else {
    const doc = parseDocument(text);
    const definition = doc.functions.find((func) => func.name === last);
    if (definition) {
      const rendered = definition.params.map((param) => `${param.name}${param.default !== null ? ' = ' + param.default : ''}`);
      label = `${definition.name}(${rendered.join(', ')})`;
      parameters = definition.params.map((param) => ({
        label: `${param.name}${param.default !== null ? ' = ' + param.default : ''}`,
        documentation: param.default !== null ? `Optional. Default: ${param.default}` : 'Required argument.'
      }));
      documentation = `Defined on line ${definition.line + 1}.`;
    }
  }
  if (label === '') {
    return null;
  }
  let activeParameter = 0;
  let nestedParen = 0;
  let nestedBracket = 0;
  for (let index = parenIndex + 1; index < Math.min(offset, masked.length); index += 1) {
    const ch = masked[index];
    if (ch === '(') {
      nestedParen += 1;
    } else if (ch === ')') {
      nestedParen = Math.max(0, nestedParen - 1);
    } else if (ch === '[') {
      nestedBracket += 1;
    } else if (ch === ']') {
      nestedBracket = Math.max(0, nestedBracket - 1);
    } else if (ch === ',' && nestedParen === 0 && nestedBracket === 0) {
      activeParameter += 1;
    }
  }
  if (parameters.length > 0) {
    activeParameter = Math.min(activeParameter, parameters.length - 1);
  } else {
    activeParameter = 0;
  }
  signature = { label, parameters, documentation, activeParameter };
  return {
    signatures: [signature],
    activeSignature: 0,
    activeParameter
  };
}

function parseCheckOutput(output) {
  const diagnostics = [];
  const lines = String(output || '').split(/\r?\n/u);
  for (let index = 0; index < lines.length; index += 1) {
    const match = /^Oops! Line (\d+): (.*)$/u.exec(lines[index]);
    if (!match) {
      continue;
    }
    const lineNumber = Number(match[1]);
    const message = match[2];
    let character = 0;
    let endCharacter = null;
    if (index + 1 < lines.length && /^  /u.test(lines[index + 1])) {
      const sourceLine = lines[index + 1].slice(2);
      endCharacter = sourceLine.length;
      if (index + 2 < lines.length && lines[index + 2].includes('^')) {
        const caret = lines[index + 2].indexOf('^');
        if (caret >= 2) {
          character = caret - 2;
          endCharacter = Math.min(sourceLine.length, character + 1);
        }
      }
    }
    diagnostics.push({
      line: Math.max(0, lineNumber - 1),
      character,
      endCharacter,
      message
    });
  }
  return diagnostics;
}

function diagnosticsForOutput(output, text) {
  const lineLengths = String(text || '').split('\n').map((line) => line.replace(/\r$/u, '').length);
  return parseCheckOutput(output).map((item) => {
    const maxLength = lineLengths[item.line] ?? 0;
    let endCharacter = item.endCharacter;
    if (endCharacter === null || endCharacter > maxLength) {
      endCharacter = maxLength;
    }
    if (endCharacter <= item.character) {
      endCharacter = Math.min(maxLength, item.character + 1);
      if (endCharacter <= item.character && item.character > 0) {
        return { ...item, character: Math.max(0, item.character - 1), endCharacter: item.character };
      }
    }
    return { line: item.line, character: Math.min(item.character, maxLength), endCharacter, message: item.message };
  });
}

function tokensIn(masked) {
  const tokens = [];
  const regex = /[\p{L}_][\p{L}\p{N}_]*/gu;
  let match;
  while ((match = regex.exec(masked)) !== null) {
    tokens.push({ value: match[0], start: match.index, end: match.index + match[0].length });
  }
  return tokens;
}

function occurrencesOf(text, name) {
  const masked = maskSource(text);
  return tokensIn(masked).filter((token) => token.value === name).map((token) => {
    const start = offsetToPosition(text, token.start);
    const end = offsetToPosition(text, token.end);
    return { start, end, offset: token.start };
  });
}

function resolvedAt(text, offset) {
  const doc = parseDocument(text);
  const word = identifierAt(doc.masked, offset);
  if (!word) {
    return null;
  }
  if (memberInfo(text, doc.masked, word)) {
    return null;
  }
  const before = doc.masked.slice(0, word.start).replace(/[ \t]+$/u, '');
  if (before.endsWith('.')) {
    return null;
  }
  const position = offsetToPosition(text, word.start);
  const definition = resolveDefinition(doc, word.value, position.line);
  if (!definition) {
    return null;
  }
  return { doc, word, definition, position };
}

function sameDefinition(a, b) {
  return Boolean(a && b) && a.kind === b.kind && a.line === b.line && a.character === b.character && a.name === b.name;
}

function definitionAt(text, offset) {
  const resolved = resolvedAt(text, offset);
  if (!resolved) {
    return null;
  }
  const definition = resolved.definition;
  return {
    name: resolved.word.value,
    line: definition.line,
    character: definition.character
  };
}

function referencesAt(text, offset, includeDeclaration) {
  const resolved = resolvedAt(text, offset);
  if (!resolved) {
    return null;
  }
  const doc = resolved.doc;
  const target = resolved.definition;
  const starts = lineStarts(text);
  const declarationOffset = (starts[target.line] || 0) + target.character;
  const occurrences = occurrencesOf(text, resolved.word.value).filter((item) => {
    const position = offsetToPosition(text, item.offset);
    const resolvedItem = resolveDefinition(doc, resolved.word.value, position.line);
    return sameDefinition(resolvedItem, target);
  });
  const filtered = includeDeclaration
    ? occurrences
    : occurrences.filter((item) => item.offset !== declarationOffset);
  return { name: resolved.word.value, occurrences: filtered };
}

function highlightsAt(text, offset) {
  const resolved = resolvedAt(text, offset);
  if (!resolved) {
    return [];
  }
  const doc = resolved.doc;
  const target = resolved.definition;
  return occurrencesOf(text, resolved.word.value).filter((item) => {
    const position = offsetToPosition(text, item.offset);
    const resolvedItem = resolveDefinition(doc, resolved.word.value, position.line);
    return sameDefinition(resolvedItem, target);
  });
}

function foldingRanges(text) {
  const masked = maskSource(text);
  const lines = masked.split('\n');
  const indentOf = (line) => /^[ \t]*/u.exec(line)[0].replace(/\t/g, '    ').length;
  const ranges = [];
  for (let start = 0; start < lines.length; start += 1) {
    const trimmed = lines[start].trim();
    if (!trimmed.endsWith(':')) {
      continue;
    }
    const base = indentOf(lines[start]);
    let end = start;
    for (let line = start + 1; line < lines.length; line += 1) {
      if (!lines[line].trim()) {
        continue;
      }
      if (indentOf(lines[line]) <= base) {
        break;
      }
      end = line;
    }
    if (end > start) {
      ranges.push({ start, end });
    }
  }
  return ranges;
}

function quickFixFor(message, lineText) {
  if (/uses the spelling `color`/u.test(message)) {
    const match = /\bcolour\b/u.exec(lineText);
    if (match) {
      return { find: 'colour', replace: 'color', start: match.index, end: match.index + match[0].length };
    }
  }
  if (/Use `==`/u.test(message)) {
    for (let index = 0; index < lineText.length; index += 1) {
      if (lineText[index] === '=' && lineText[index + 1] !== '=' && lineText[index - 1] !== '=' && lineText[index - 1] !== '!' && lineText[index - 1] !== '<' && lineText[index - 1] !== '>') {
        return { find: '=', replace: '==', start: index, end: index + 1 };
      }
    }
  }
  return null;
}

function completionSignatures() {
  return { BUILTINS, METHODS, KEYWORDS };
}

module.exports = {
  KEYWORDS,
  FUTURE_KEYWORDS,
  BUILTINS,
  METHODS,
  FILE_METHODS,
  isIdentStart,
  isIdentContinue,
  isValidName,
  isReservedName,
  maskSource,
  lineStarts,
  offsetToPosition,
  identifierAt,
  parseDocument,
  resolveDefinition,
  hoverAt,
  completionContext,
  completionsFor,
  signatureAt,
  parseCheckOutput,
  diagnosticsForOutput,
  occurrencesOf,
  definitionAt,
  referencesAt,
  highlightsAt,
  foldingRanges,
  quickFixFor,
  completionSignatures
};
