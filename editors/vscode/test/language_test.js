'use strict';

const assert = require('assert');
const language = require('../language.js');

function test(name, callback) {
  try {
    callback();
    console.log('ok ' + name);
  } catch (error) {
    console.error('not ok ' + name);
    throw error;
  }
}

test('keywords, builtins, and methods are present', () => {
  for (const name of ['let', 'const', 'path', 'dict', 'list', 'record', 'enum', 'func', 'if', 'elif', 'else', 'while', 'for', 'return', 'break', 'continue', 'pass', 'stop', 'suppress', 'try', 'catch', 'import', 'export', 'global', 'match', 'case']) {
    assert.ok(language.KEYWORDS[name], name);
  }
  for (const name of ['output', 'output.nl', 'input', 'len', 'str', 'int', 'float', 'flt', 'bool', 'boolean', 'abs', 'floor', 'ceil', 'sqrt', 'min', 'max', 'range', 'round', 'random', 'sleep', 'sin', 'cos', 'tan', 'log', 'exp', 'clamp', 'now']) {
    assert.ok(language.BUILTINS[name], name);
  }
  for (const name of ['len', 'contains', 'cap', 'caps', 'up', 'low', 'count', 'find', 'add', 'insert', 'remove', 'pop', 'sort', 'sum', 'keys', 'values', 'enumerate', 'split', 'join', 'trim', 'replace', 'starts_with', 'ends_with', 'file.create', 'file.trash', 'list', 'write', 'read']) {
    assert.ok(language.METHODS[name], name);
  }
});

test('phase 2 documentation matches implemented semantics', () => {
  assert.ok(language.KEYWORDS.const.documentation.includes('lists'));
  assert.ok(language.KEYWORDS.const.documentation.includes('records'));
  assert.ok(language.KEYWORDS.for.documentation.includes('list'));
  assert.ok(language.KEYWORDS.record.documentation.includes('field order'));
  assert.ok(language.KEYWORDS.enum.documentation.includes('Name.case'));
  assert.ok(language.KEYWORDS.try.documentation.includes('runtime and host'));
  assert.ok(!language.KEYWORDS.try.documentation.includes('catches runtime and unresolved-name'));
  assert.ok(language.KEYWORDS.catch.documentation.includes('runtime` or `host'));
  assert.ok(language.KEYWORDS.match.documentation.includes('Result.ok'));
  assert.ok(language.BUILTINS.len.parameters[0].documentation.includes('list'));
  assert.ok(language.BUILTINS.bool.documentation.includes('empty list or dictionary'));
  assert.strictEqual(language.METHODS.trim.signature, 'trim()');
  assert.ok(language.METHODS.keys.documentation.includes('keyed dictionary'));
  assert.ok(language.METHODS.enumerate.documentation.includes('[key, value]'));
  assert.ok(language.METHODS.add.documentation.includes('list'));
  assert.ok(language.METHODS.sort.documentation.includes('only numbers or only text'));
  for (const deferred of ['map', 'filter', 'reduce']) {
    assert.ok(!Object.prototype.hasOwnProperty.call(language.METHODS, deferred), deferred);
  }
});

test('maskSource hides text and comments without moving offsets', () => {
  const source = 'let colour = "colour"; // colour //\noutput.nl(colour);\n';
  const masked = language.maskSource(source);
  assert.strictEqual(masked.length, source.length);
  assert.strictEqual(masked.indexOf('colour'), 4);
  assert.strictEqual(masked.lastIndexOf('colour'), source.lastIndexOf('colour'));
  assert.strictEqual(masked.split('colour').length, 3);
  assert.strictEqual(masked.slice(20, 42).includes('colour'), false);
  const maskedComment = language.maskSource('let x = 1; // comment //\nlet y = 2;');
  assert.strictEqual(maskedComment.length, 'let x = 1; // comment //\nlet y = 2;'.length);
  assert.ok(!maskedComment.includes('comment'));
  assert.ok(maskedComment.includes('let y = 2;'));
});

test('completion offers keywords, builtins, functions, and variables', () => {
  const source = 'const LIMIT = 10;\nlet total = 1;\nfunc greet(name, punct="!"):\n    return name + punct;\n';
  const labels = language.completionsFor(source, source.length).map((item) => item.label);
  for (const label of ['let', 'const', 'dict', 'path', 'output', 'output.nl', 'len', 'round', 'greet', 'LIMIT', 'total']) {
    assert.ok(labels.includes(label), label);
  }
  assert.ok(!labels.includes('name'));
  assert.ok(!labels.includes('punct'));
  const inside = source.indexOf('    return name + punct');
  const locals = language.completionsFor(source, inside).map((item) => item.label);
  for (const label of ['name', 'punct', 'greet', 'LIMIT', 'total']) {
    assert.ok(locals.includes(label), label);
  }
  const filtered = language.completionsFor(source + 'gr', source.length + 2).map((item) => item.label);
  assert.deepStrictEqual(filtered, ['greet']);
});

test('completion switches context after a dot', () => {
  assert.deepStrictEqual(language.completionsFor('output.', 7).map((item) => item.label), ['nl']);
  assert.deepStrictEqual(language.completionsFor('notes.file.', 11).map((item) => item.label), ['create', 'trash']);
  const methods = language.completionsFor('fruits.', 7).map((item) => item.label);
  assert.ok(methods.includes('add'));
  assert.ok(methods.includes('remove'));
  assert.ok(methods.includes('file.create'));
  const afterConst = language.completionsFor('const ', 6).map((item) => item.label);
  assert.deepStrictEqual(afterConst, ['dict', 'path']);
});

test('completion finds method names after a path', () => {
  const source = 'path notes = "~/notes";\nnotes.file.cre';
  const offset = source.length;
  assert.deepStrictEqual(language.completionsFor(source, offset).map((item) => item.label), ['create']);
});

test('hover explains keywords, builtins, variables, and methods', () => {
  const source = 'let total = 10;\nconst LIMIT = 2;\noutput.nl(total);\n';
  const keyword = language.hoverAt(source, source.indexOf('let') + 1);
  assert.strictEqual(keyword.signature, 'let');
  const builtin = language.hoverAt(source, source.indexOf('output') + 1);
  assert.strictEqual(builtin.signature, 'output(...values)');
  const variable = language.hoverAt(source, source.indexOf('total') + 1);
  assert.ok(variable.signature.includes('variable total'));
  const pathSource = 'path notes = "~/notes";\nnotes.file.create("a.txt");\n';
  const method = language.hoverAt(pathSource, pathSource.indexOf('create') + 1);
  assert.strictEqual(method.signature, 'file.create(name, contents?)');
  const readSource = 'path notes = "~/notes";\nnotes.read();\n';
  const read = language.hoverAt(readSource, readSource.indexOf('read') + 1);
  assert.strictEqual(read.signature, 'read()');
});

test('signature help tracks user functions and builtins', () => {
  const source = 'func greet(name, punct="!"):\n    return name + punct;\ngreet("Ada", ';
  const help = language.signatureAt(source, source.length);
  assert.strictEqual(help.signatures[0].label, 'greet(name, punct = "!")');
  assert.strictEqual(help.activeParameter, 1);
  const nested = 'output.nl(min(1, ';
  const builtin = language.signatureAt(nested, nested.length);
  assert.strictEqual(builtin.signatures[0].label, 'min(a, b)');
  assert.strictEqual(builtin.activeParameter, 1);
  const pathCall = 'path notes = "~/notes";\nnotes.file.create("a.txt", ';
  const method = language.signatureAt(pathCall, pathCall.length);
  assert.strictEqual(method.signatures[0].label, 'file.create(name, contents?)');
  assert.strictEqual(method.activeParameter, 1);
  const round = 'round(2.5';
  assert.strictEqual(language.signatureAt(round, round.length).signatures[0].label, 'round(value)');
});

test('document parsing finds top-level and local definitions', () => {
  const source = [
    'const LIMIT = 3;',
    'const dict CONFIG = ["debug": true];',
    'path notes = "~/notes";',
    'dict scores = ["a": 1];',
    'let total = 0;',
    'func greet(name, punct="!"):',
    '    let local = name + punct;',
    '    for ch in local:',
    '        output(ch);',
    '    return local;',
    'output.nl(greet("Ada"));'
  ].join('\n');
  const doc = language.parseDocument(source);
  const names = doc.topLevel.map((symbol) => symbol.name);
  assert.deepStrictEqual(names, ['LIMIT', 'CONFIG', 'notes', 'scores', 'total', 'greet']);
  const func = doc.topLevel.find((symbol) => symbol.name === 'greet');
  assert.strictEqual(func.kind, 'function');
  assert.strictEqual(func.line, 5);
  assert.strictEqual(func.endLine, 9);
  assert.deepStrictEqual(func.children.map((child) => child.name), ['local', 'ch']);
  const params = doc.definitions.filter((definition) => definition.kind === 'parameter' && definition.name === 'punct');
  assert.strictEqual(params[0].default, '"!"');
});

test('definition and references resolve variables and functions', () => {
  const source = [
    'let total = 0;',
    'func add(value):',
    '    let total = value;',
    '    return total;',
    'output.nl(add(2));'
  ].join('\n');
  const use = source.lastIndexOf('add');
  const def = language.definitionAt(source, use + 1);
  assert.deepStrictEqual(def, { name: 'add', line: 1, character: 5 });
  const upperUse = source.indexOf('total') + 1;
  const upperDef = language.definitionAt(source, upperUse);
  assert.strictEqual(upperDef.line, 0);
  const localUse = source.lastIndexOf('total');
  const localDef = language.definitionAt(source, localUse + 1);
  assert.strictEqual(localDef.line, 2);
  const refs = language.referencesAt(source, use + 1, true);
  assert.strictEqual(refs.occurrences.length, 2);
  const withoutDeclaration = language.referencesAt(source, use + 1, false);
  assert.strictEqual(withoutDeclaration.occurrences.length, 1);
  assert.strictEqual(withoutDeclaration.occurrences[0].start.line, 4);
});

test('references ignore text and comments', () => {
  const source = 'let total = 1;\noutput.nl("total"); // total //\noutput.nl(total);\n';
  const refs = language.referencesAt(source, source.indexOf('total') + 1, true);
  assert.strictEqual(refs.occurrences.length, 2);
  const highlights = language.highlightsAt(source, source.indexOf('total') + 1);
  assert.strictEqual(highlights.length, 2);
});

test('diagnostics parse compiler output with and without carets', () => {
  const output = 'Oops! Line 3: I expected a value here, but found `;`.\n  let x = ;\n          ^\nOops! Line 5: Something else.\n';
  const parsed = language.parseCheckOutput(output);
  assert.strictEqual(parsed.length, 2);
  assert.strictEqual(parsed[0].line, 2);
  assert.strictEqual(parsed[0].character, 8);
  assert.strictEqual(parsed[1].line, 4);
  const mapped = language.diagnosticsForOutput(output, 'line one\nline two\nlet x = ;\nline four\nbad line here\n');
  assert.strictEqual(mapped[0].endCharacter, 9);
  assert.strictEqual(mapped[1].character, 0);
  assert.strictEqual(mapped[1].endCharacter, 13);
});

test('folding ranges follow indentation blocks', () => {
  const source = [
    'func greet():',
    '    if true:',
    '        output.nl("hi");',
    '    return 1;',
    'output.nl(greet());'
  ].join('\n');
  const ranges = language.foldingRanges(source);
  assert.deepStrictEqual(ranges, [
    { start: 0, end: 3 },
    { start: 1, end: 2 }
  ]);
});

test('quick fixes cover colour and comparison spelling', () => {
  const colour = language.quickFixFor('Turtly uses the spelling `color`, not `colour`. Change `colour` to `color`.', 'let colour = 1;');
  assert.deepStrictEqual(colour, { find: 'colour', replace: 'color', start: 4, end: 10 });
  const equals = language.quickFixFor('Use `==` to compare in an `if` condition. `=` is only for `let` and for named arguments.', 'if x = 1:');
  assert.deepStrictEqual(equals, { find: '=', replace: '==', start: 5, end: 6 });
  assert.strictEqual(language.quickFixFor('Something else.', 'let x = 1;'), null);
});

test('names and reserved words are validated', () => {
  assert.ok(language.isValidName('score_2'));
  assert.ok(language.isValidName('café'));
  assert.ok(!language.isValidName('2score'));
  assert.ok(!language.isValidName('two words'));
  assert.ok(language.isReservedName('let'));
  assert.ok(language.isReservedName('output'));
  assert.ok(language.isReservedName('window'));
  assert.ok(!language.isReservedName('score'));
});

test('references and highlights respect function scope', () => {
  const source = [
    'let total = 0;',
    'func bump():',
    '    let total = 1;',
    '    return total;',
    'output.nl(total, bump());'
  ].join('\n');
  const use = source.lastIndexOf('total');
  const refs = language.referencesAt(source, use + 1, true);
  assert.strictEqual(refs.occurrences.length, 2);
  assert.strictEqual(refs.occurrences[0].start.line, 0);
  assert.strictEqual(refs.occurrences[1].start.line, 4);
  const local = source.indexOf('total', source.indexOf('let total = 1'));
  const localRefs = language.referencesAt(source, local + 1, true);
  assert.strictEqual(localRefs.occurrences.length, 2);
  assert.ok(localRefs.occurrences.every((item) => item.start.line === 2 || item.start.line === 3));
  assert.strictEqual(language.highlightsAt(source, use + 1).length, 2);
  assert.strictEqual(language.referencesAt('let x = 1;\noutput.nl("x"); // x //\n', 5, true).occurrences.length, 1);
});

test('document parsing finds list, record, and enum definitions', () => {
  const source = [
    'record User:',
    '    name',
    '    age',
    'enum Result:',
    '    ok',
    '    error',
    'list values = [1, 2];',
    'let user = User("Ada", 42);',
    'output.nl(user, values, Result.ok);'
  ].join('\n');
  const doc = language.parseDocument(source);
  assert.deepStrictEqual(doc.topLevel.map((symbol) => symbol.name), ['User', 'Result', 'values', 'user']);
  assert.strictEqual(doc.topLevel.find((symbol) => symbol.name === 'User').kind, 'record');
  assert.strictEqual(doc.topLevel.find((symbol) => symbol.name === 'Result').kind, 'enum');
  assert.strictEqual(doc.topLevel.find((symbol) => symbol.name === 'values').kind, 'list');
  const labels = language.completionsFor(source + '\n', source.length + 1).map((item) => item.label);
  for (const label of ['User', 'Result', 'values', 'user']) {
    assert.ok(labels.includes(label), label);
  }
});

test('phase 2 completions, hovers, and signatures work', () => {
  const memberLabels = language.completionsFor('values.', 7).map((item) => item.label);
  for (const label of ['insert', 'pop', 'sort', 'sum', 'keys', 'values', 'enumerate', 'split', 'join', 'trim', 'replace', 'starts_with', 'ends_with']) {
    assert.ok(memberLabels.includes(label), label);
  }
  const builtinLabels = language.completionsFor('cl', 2).map((item) => item.label);
  assert.deepStrictEqual(builtinLabels, ['clamp']);
  assert.strictEqual(language.hoverAt('list values = [1];', 1).signature, 'list');
  assert.strictEqual(language.hoverAt('" x ".trim();', 7).signature, 'trim()');
  assert.strictEqual(language.hoverAt('scores.keys();', 8).signature, 'keys()');
  assert.ok(language.hoverAt('" x ".trim();', 7).documentation.includes('whitespace'));
  assert.strictEqual(language.signatureAt('clamp(1, ', 9).signatures[0].label, 'clamp(value, low, high)');
  assert.strictEqual(language.signatureAt('clamp(1, ', 9).activeParameter, 1);
  assert.strictEqual(language.signatureAt('values.replace("a", "', 20).signatures[0].label, 'replace(old, new)');
  assert.strictEqual(language.signatureAt('values.replace("a", "', 20).activeParameter, 1);
  assert.strictEqual(language.signatureAt('values.join(', 12).signatures[0].label, 'join(separator?)');
});

test('completion filters locals from other functions and call members', () => {
  const source = [
    'func one(alpha):',
    '    let local = alpha;',
    '    return local;',
    'func two(beta):',
    '    return beta'
  ].join('\n');
  const labels = language.completionsFor(source, source.indexOf('    return beta')).map((item) => item.label);
  assert.ok(labels.includes('beta'));
  assert.ok(!labels.includes('alpha'));
  assert.ok(!labels.includes('local'));
  assert.ok(labels.includes('one'));
  const callSource = 'func one(alpha):\n    return alpha;\ncall.';
  const called = language.completionsFor(callSource, callSource.length).map((item) => item.label);
  assert.deepStrictEqual(called, ['one']);
});

console.log('all language tests passed');
