'use strict';

const fs = require('fs');
const os = require('os');
const path = require('path');
const cp = require('child_process');
const vscode = require('vscode');
const language = require('./language.js');

const DIAGNOSTIC_SOURCE = 'turtly';
let output = null;
let diagnostics = null;
let timers = new Map();
let generations = new Map();
let sequence = 0;
let missingExecutableReported = false;

function quoteArgument(value) {
  return '"' + value.replace(/"/g, '\\"') + '"';
}

function quoteCommand(value) {
  if (process.platform === 'win32' && !/\s/.test(value)) {
    return value;
  }
  return quoteArgument(value);
}

function buildCommand(executable, subcommand, file, showSuppressed) {
  const parts = [quoteCommand(executable), subcommand, quoteArgument(file)];
  if (showSuppressed && subcommand === 'run') {
    parts.push('--show-suppressed');
  }
  return parts.join(' ');
}

function executableCandidates() {
  const home = os.homedir();
  if (process.platform === 'win32') {
    const candidates = [path.join(home, '.local', 'bin', 'turtly.exe')];
    if (process.env.LOCALAPPDATA) {
      candidates.unshift(path.join(process.env.LOCALAPPDATA, 'Turtly', 'turtly.exe'));
    }
    return candidates;
  }
  return [
    path.join(home, '.local', 'bin', 'turtly'),
    path.join(home, 'bin', 'turtly'),
    '/usr/local/bin/turtly',
    '/usr/bin/turtly'
  ];
}

function isExecutable(candidate) {
  try {
    const mode = process.platform === 'win32' ? fs.constants.F_OK : fs.constants.X_OK;
    fs.accessSync(candidate, mode);
    return true;
  } catch (error) {
    return false;
  }
}

function resolveExecutable(configured) {
  const value = configured && configured.trim() ? configured.trim() : 'turtly';
  if (value !== 'turtly') {
    return value;
  }
  for (const candidate of executableCandidates()) {
    if (isExecutable(candidate)) {
      return candidate;
    }
  }
  return value;
}

function ensureOutput() {
  if (!output) {
    output = vscode.window.createOutputChannel('Turtly');
  }
  return output;
}

async function runOnCurrentFile(subcommand) {
  const editor = vscode.window.activeTextEditor;
  if (!editor || editor.document.languageId !== 'turtly') {
    vscode.window.showErrorMessage('Open a Turtly (.trtl) file first.');
    return;
  }
  if (editor.document.isUntitled) {
    vscode.window.showErrorMessage('Save the file with a .trtl extension first.');
    return;
  }
  if (editor.document.isDirty) {
    const saved = await editor.document.save();
    if (!saved) {
      vscode.window.showErrorMessage('The file could not be saved, so it was not run.');
      return;
    }
  }

  const file = editor.document.uri.fsPath;
  const configuration = vscode.workspace.getConfiguration('turtly');
  const executable = resolveExecutable(configuration.get('executablePath', 'turtly'));
  const showSuppressed = configuration.get('showSuppressed', false);
  const command = buildCommand(executable, subcommand, file, showSuppressed);
  const terminal = vscode.window.createTerminal({
    name: 'Turtly: ' + path.basename(file),
    cwd: path.dirname(file)
  });
  terminal.show();
  terminal.sendText(command);
}

function completionItemKind(kind) {
  const kinds = vscode.CompletionItemKind;
  switch (kind) {
    case 'keyword': return kinds.Keyword;
    case 'function': return kinds.Function;
    case 'method': return kinds.Method;
    case 'constant': return kinds.Constant;
    case 'variable': return kinds.Variable;
    default: return kinds.Text;
  }
}

class TurtlyCompletionProvider {
  provideCompletionItems(document, position) {
    const text = document.getText();
    const offset = document.offsetAt(position);
    const context = language.completionContext(text, offset);
    const items = [];
    const replaceRange = new vscode.Range(document.positionAt(context.start), document.positionAt(context.end));
    for (const entry of language.completionsFor(text, offset)) {
      const item = new vscode.CompletionItem(entry.label, completionItemKind(entry.kind));
      item.insertText = entry.insertText;
      item.detail = entry.detail;
      item.documentation = new vscode.MarkdownString(entry.documentation);
      item.range = replaceRange;
      item.filterText = entry.label;
      items.push(item);
    }
    return new vscode.CompletionList(items, false);
  }
}

class TurtlyHoverProvider {
  provideHover(document, position) {
    const text = document.getText();
    const result = language.hoverAt(text, document.offsetAt(position));
    if (!result) {
      return null;
    }
    const markdown = new vscode.MarkdownString();
    markdown.appendCodeblock(result.signature, 'turtly');
    markdown.appendMarkdown('\n\n' + result.documentation);
    const range = new vscode.Range(document.positionAt(result.range.start), document.positionAt(result.range.end));
    return new vscode.Hover(markdown, range);
  }
}

class TurtlySignatureHelpProvider {
  provideSignatureHelp(document, position) {
    const result = language.signatureAt(document.getText(), document.offsetAt(position));
    if (!result) {
      return null;
    }
    const help = new vscode.SignatureHelp();
    help.activeSignature = result.activeSignature;
    help.activeParameter = result.activeParameter;
    help.signatures = result.signatures.map((signature) => {
      const info = new vscode.SignatureInformation(signature.label, new vscode.MarkdownString(signature.documentation));
      info.parameters = signature.parameters.map((parameter) =>
        new vscode.ParameterInformation(parameter.label, new vscode.MarkdownString(parameter.documentation || '')));
      return info;
    });
    return help;
  }
}

class TurtlyDefinitionProvider {
  provideDefinition(document, position) {
    const result = language.definitionAt(document.getText(), document.offsetAt(position));
    if (!result) {
      return null;
    }
    return new vscode.Location(document.uri, new vscode.Position(result.line, result.character));
  }
}

class TurtlyReferenceProvider {
  provideReferences(document, position, context) {
    const result = language.referencesAt(document.getText(), document.offsetAt(position), context.includeDeclaration);
    if (!result) {
      return [];
    }
    return result.occurrences.map((occurrence) => new vscode.Location(
      document.uri,
      new vscode.Range(
        new vscode.Position(occurrence.start.line, occurrence.start.character),
        new vscode.Position(occurrence.end.line, occurrence.end.character)
      )
    ));
  }
}

class TurtlyRenameProvider {
  prepareRename(document, position) {
    const result = language.definitionAt(document.getText(), document.offsetAt(position));
    if (!result) {
      return null;
    }
    const word = language.identifierAt(language.maskSource(document.getText()), document.offsetAt(position));
    if (!word) {
      return null;
    }
    return new vscode.Range(document.positionAt(word.start), document.positionAt(word.end));
  }

  provideRenameEdits(document, position, newName) {
    if (!language.isValidName(newName) || language.isReservedName(newName)) {
      throw new Error('Pick a name that starts with a letter or underscore, uses only letters, numbers, or underscores, and is not a keyword or built-in.');
    }
    const result = language.referencesAt(document.getText(), document.offsetAt(position), true);
    if (!result || result.occurrences.length === 0) {
      return null;
    }
    const edit = new vscode.WorkspaceEdit();
    for (const occurrence of result.occurrences) {
      edit.replace(
        document.uri,
        new vscode.Range(
          new vscode.Position(occurrence.start.line, occurrence.start.character),
          new vscode.Position(occurrence.end.line, occurrence.end.character)
        ),
        newName
      );
    }
    return edit;
  }
}

class TurtlyHighlightProvider {
  provideDocumentHighlights(document, position) {
    return language.highlightsAt(document.getText(), document.offsetAt(position)).map((occurrence) =>
      new vscode.DocumentHighlight(new vscode.Range(
        new vscode.Position(occurrence.start.line, occurrence.start.character),
        new vscode.Position(occurrence.end.line, occurrence.end.character)
      )));
  }
}

function symbolKind(kind) {
  const kinds = vscode.SymbolKind;
  switch (kind) {
    case 'function': return kinds.Function;
    case 'constant':
    case 'constant dictionary':
    case 'constant path': return kinds.Constant;
    case 'dictionary': return kinds.Object;
    case 'path': return kinds.File;
    case 'parameter':
    case 'loop variable':
    case 'variable': return kinds.Variable;
    default: return kinds.Variable;
  }
}

class TurtlyDocumentSymbolProvider {
  provideDocumentSymbols(document) {
    const doc = language.parseDocument(document.getText());
    const lines = document.getText().split('\n');
    const convert = (symbol) => {
      const start = new vscode.Position(symbol.line, 0);
      const endLine = Math.min(symbol.endLine, lines.length - 1);
      const end = new vscode.Position(endLine, (lines[endLine] || '').length);
      const selection = new vscode.Range(
        new vscode.Position(symbol.line, symbol.character),
        new vscode.Position(symbol.line, symbol.character + symbol.name.length)
      );
      const result = new vscode.DocumentSymbol(
        symbol.name,
        symbol.detail || symbol.kind,
        symbolKind(symbol.kind),
        new vscode.Range(start, end),
        selection
      );
      result.children = (symbol.children || []).map(convert);
      return result;
    };
    return doc.topLevel.map(convert);
  }
}

class TurtlyFoldingRangeProvider {
  provideFoldingRanges(document) {
    return language.foldingRanges(document.getText()).map((range) =>
      new vscode.FoldingRange(range.start, range.end, vscode.FoldingRangeKind.Region));
  }
}

class TurtlyCodeActionProvider {
  provideCodeActions(document, range, context) {
    const actions = [];
    for (const diagnostic of context.diagnostics) {
      if (diagnostic.source !== DIAGNOSTIC_SOURCE) {
        continue;
      }
      const lineText = document.lineAt(diagnostic.range.start.line).text;
      const fix = language.quickFixFor(diagnostic.message, lineText);
      if (!fix) {
        continue;
      }
      const action = new vscode.CodeAction(`Replace \`${fix.find}\` with \`${fix.replace}\``, vscode.CodeActionKind.QuickFix);
      action.edit = new vscode.WorkspaceEdit();
      action.edit.replace(
        document.uri,
        new vscode.Range(
          new vscode.Position(diagnostic.range.start.line, fix.start),
          new vscode.Position(diagnostic.range.start.line, fix.end)
        ),
        fix.replace
      );
      action.diagnostics = [diagnostic];
      action.isPreferred = true;
      actions.push(action);
    }
    return actions;
  }
}

function clearDiagnostics(uri) {
  if (diagnostics) {
    diagnostics.delete(uri);
  }
}

function runCheck(document, token) {
  if (!diagnostics) {
    return;
  }
  const configuration = vscode.workspace.getConfiguration('turtly');
  if (!configuration.get('diagnostics.enabled', true)) {
    clearDiagnostics(document.uri);
    return;
  }
  if (document.isUntitled) {
    clearDiagnostics(document.uri);
    return;
  }
  const generation = sequence += 1;
  generations.set(document.uri.toString(), generation);
  const executable = resolveExecutable(configuration.get('executablePath', 'turtly'));
  const temp = path.join(os.tmpdir(), `turtly-check-${process.pid}-${generation}.trtl`);
  try {
    fs.writeFileSync(temp, document.getText(), 'utf8');
  } catch (error) {
    ensureOutput().appendLine(`Could not prepare a check file: ${error.message}`);
    return;
  }
  cp.execFile(executable, ['check', temp], { timeout: 8000, windowsHide: true }, (error, stdout, stderr) => {
    try {
      fs.unlinkSync(temp);
    } catch (cleanupError) {
      void cleanupError;
    }
    if (document.isClosed || (token && token.isCancellationRequested) || generations.get(document.uri.toString()) !== generation) {
      return;
    }
    const combined = `${stdout || ''}\n${stderr || ''}`;
    if (error && error.code === 'ENOENT') {
      clearDiagnostics(document.uri);
      if (!missingExecutableReported) {
        missingExecutableReported = true;
        ensureOutput().appendLine(`Turtly executable not found: ${executable}`);
        ensureOutput().appendLine('Set `turtly.executablePath` to the full path of your Turtly executable.');
        vscode.window.showWarningMessage('Turtly executable not found. Set `turtly.executablePath` to enable diagnostics.');
      }
      return;
    }
    const items = language.diagnosticsForOutput(combined, document.getText()).map((item) => {
      const line = Math.min(item.line, Math.max(0, document.lineCount - 1));
      const lineText = document.lineAt(line).text;
      const startCharacter = Math.min(item.character, lineText.length);
      const endCharacter = Math.min(Math.max(item.endCharacter, startCharacter + 1), lineText.length);
      const diagnostic = new vscode.Diagnostic(
        new vscode.Range(new vscode.Position(line, startCharacter), new vscode.Position(line, Math.max(startCharacter, endCharacter))),
        item.message,
        vscode.DiagnosticSeverity.Error
      );
      diagnostic.source = DIAGNOSTIC_SOURCE;
      return diagnostic;
    });
    if (items.length === 0 && error && combined.trim()) {
      ensureOutput().appendLine(combined.trim());
    }
    diagnostics.set(document.uri, items);
  });
}

function scheduleCheck(document, immediate) {
  if (!diagnostics || document.languageId !== 'turtly') {
    return;
  }
  const key = document.uri.toString();
  const existing = timers.get(key);
  if (existing) {
    clearTimeout(existing);
  }
  if (immediate) {
    timers.delete(key);
    runCheck(document, null);
    return;
  }
  const timer = setTimeout(() => {
    timers.delete(key);
    if (!document.isClosed) {
      runCheck(document, null);
    }
  }, 300);
  timers.set(key, timer);
}

function activate(context) {
  diagnostics = vscode.languages.createDiagnosticCollection('turtly');
  context.subscriptions.push(diagnostics);
  context.subscriptions.push(ensureOutput());
  context.subscriptions.push(
    vscode.commands.registerCommand('turtly.runFile', () => runOnCurrentFile('run')),
    vscode.commands.registerCommand('turtly.checkFile', () => runOnCurrentFile('check')),
    vscode.commands.registerCommand('turtly.showOutput', () => ensureOutput().show(true)),
    vscode.languages.registerCompletionItemProvider('turtly', new TurtlyCompletionProvider(), '.'),
    vscode.languages.registerHoverProvider('turtly', new TurtlyHoverProvider()),
    vscode.languages.registerSignatureHelpProvider('turtly', new TurtlySignatureHelpProvider(), '(', ','),
    vscode.languages.registerDefinitionProvider('turtly', new TurtlyDefinitionProvider()),
    vscode.languages.registerReferenceProvider('turtly', new TurtlyReferenceProvider()),
    vscode.languages.registerRenameProvider('turtly', new TurtlyRenameProvider()),
    vscode.languages.registerDocumentHighlightProvider('turtly', new TurtlyHighlightProvider()),
    vscode.languages.registerDocumentSymbolProvider('turtly', new TurtlyDocumentSymbolProvider()),
    vscode.languages.registerFoldingRangeProvider('turtly', new TurtlyFoldingRangeProvider()),
    vscode.languages.registerCodeActionsProvider('turtly', new TurtlyCodeActionProvider(), {
      providedCodeActionKinds: [vscode.CodeActionKind.QuickFix]
    }),
    vscode.workspace.onDidOpenTextDocument((document) => scheduleCheck(document, true)),
    vscode.workspace.onDidSaveTextDocument((document) => scheduleCheck(document, true)),
    vscode.workspace.onDidChangeTextDocument((event) => scheduleCheck(event.document, false)),
    vscode.workspace.onDidCloseTextDocument((document) => {
      const key = document.uri.toString();
      const timer = timers.get(key);
      if (timer) {
        clearTimeout(timer);
        timers.delete(key);
      }
      generations.delete(key);
      clearDiagnostics(document.uri);
    }),
    vscode.workspace.onDidChangeConfiguration((event) => {
      if (event.affectsConfiguration('turtly')) {
        missingExecutableReported = false;
        for (const document of vscode.workspace.textDocuments) {
          scheduleCheck(document, true);
        }
      }
    })
  );
  for (const document of vscode.workspace.textDocuments) {
    scheduleCheck(document, true);
  }
}

function deactivate() {
  for (const timer of timers.values()) {
    clearTimeout(timer);
  }
  timers = new Map();
  generations = new Map();
}

module.exports = {
  activate,
  deactivate,
  buildCommand,
  resolveExecutable
};
