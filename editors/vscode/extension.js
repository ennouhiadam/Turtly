'use strict';

const fs = require('fs');
const os = require('os');
const path = require('path');
const cp = require('child_process');
const vscode = require('vscode');
const { LspClient } = require('./lsp.js');

const DIAGNOSTIC_SOURCE = 'turtly';
const LSP_ARGS = ['lsp', '--stdio'];
const DAP_ARGS = ['dap', '--stdio'];

let output = null;
let diagnostics = null;
let client = null;
let serverProcess = null;
let clientPromise = null;
let serverInitialized = false;
let serverGeneration = 0;
let unavailable = false;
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

function logOutput(message) {
  ensureOutput().appendLine(message);
}

function configuration() {
  return vscode.workspace.getConfiguration('turtly');
}

function diagnosticsEnabled() {
  return configuration().get('diagnostics.enabled', true);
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
  const settings = configuration();
  const executable = resolveExecutable(settings.get('executablePath', 'turtly'));
  const showSuppressed = settings.get('showSuppressed', false);
  const command = buildCommand(executable, subcommand, file, showSuppressed);
  const terminal = vscode.window.createTerminal({
    name: 'Turtly: ' + path.basename(file),
    cwd: path.dirname(file)
  });
  terminal.show();
  terminal.sendText(command);
}

function isTurtlyDocument(document) {
  return Boolean(document) && document.languageId === 'turtly';
}

function documentUri(document) {
  return document.uri.toString();
}

function lspPosition(position) {
  return { line: position.line, character: position.character };
}

function lspRange(range) {
  return {
    start: lspPosition(range.start),
    end: lspPosition(range.end)
  };
}

function documentPositionParams(document, position) {
  return {
    textDocument: { uri: documentUri(document) },
    position: lspPosition(position)
  };
}

function positionFromLsp(position) {
  return new vscode.Position(position.line, position.character);
}

function rangeFromLsp(range) {
  return new vscode.Range(positionFromLsp(range.start), positionFromLsp(range.end));
}

function rangeToLsp(range) {
  return lspRange(range);
}

function markdownDocumentation(value) {
  if (!value) {
    return undefined;
  }
  if (typeof value === 'string') {
    return new vscode.MarkdownString(value);
  }
  if (Array.isArray(value)) {
    const text = value.map((entry) => {
      if (typeof entry === 'string') {
        return entry;
      }
      return entry && typeof entry.value === 'string' ? entry.value : '';
    }).filter(Boolean).join('\n\n');
    return text ? new vscode.MarkdownString(text) : undefined;
  }
  if (typeof value.value === 'string') {
    return new vscode.MarkdownString(value.value);
  }
  return undefined;
}

function normalizedKind(kind, fallback) {
  if (!Number.isInteger(kind) || kind < 1) {
    return fallback;
  }
  return kind - 1;
}

function diagnosticFromLsp(item) {
  const severity = Math.min(3, Math.max(0, (item.severity || 1) - 1));
  const diagnostic = new vscode.Diagnostic(
    rangeFromLsp(item.range),
    item.message || '',
    severity
  );
  if (item.code !== undefined && item.code !== null) {
    diagnostic.code = item.code;
  }
  diagnostic.source = item.source || DIAGNOSTIC_SOURCE;
  return diagnostic;
}

function diagnosticToLsp(diagnostic) {
  const converted = {
    range: rangeToLsp(diagnostic.range),
    severity: (diagnostic.severity === undefined ? 0 : diagnostic.severity) + 1,
    source: diagnostic.source || DIAGNOSTIC_SOURCE,
    message: diagnostic.message
  };
  if (diagnostic.code !== undefined && diagnostic.code !== null) {
    converted.code = typeof diagnostic.code === 'object' && diagnostic.code !== null && 'value' in diagnostic.code
      ? diagnostic.code.value
      : diagnostic.code;
  }
  return converted;
}

function locationFromLsp(location) {
  if (!location) {
    return null;
  }
  if (location.targetUri) {
    return new vscode.Location(
      vscode.Uri.parse(location.targetUri),
      rangeFromLsp(location.targetSelectionRange || location.targetRange)
    );
  }
  if (location.uri) {
    return new vscode.Location(vscode.Uri.parse(location.uri), rangeFromLsp(location.range));
  }
  return null;
}

function workspaceEditFromLsp(edit) {
  const workspaceEdit = new vscode.WorkspaceEdit();
  if (!edit) {
    return workspaceEdit;
  }
  const changes = edit.changes || {};
  for (const uri of Object.keys(changes)) {
    const target = vscode.Uri.parse(uri);
    for (const change of changes[uri] || []) {
      workspaceEdit.replace(target, rangeFromLsp(change.range), change.newText || '');
    }
  }
  return workspaceEdit;
}

function symbolFromLsp(symbol) {
  const kind = normalizedKind(symbol.kind, vscode.SymbolKind.Variable);
  const range = rangeFromLsp(symbol.range);
  const selection = rangeFromLsp(symbol.selectionRange || symbol.range);
  const result = new vscode.DocumentSymbol(
    symbol.name || '',
    symbol.detail || '',
    kind,
    range,
    selection
  );
  result.children = (symbol.children || []).map(symbolFromLsp);
  return result;
}

function workspaceRootUri() {
  const folder = vscode.workspace.workspaceFolders && vscode.workspace.workspaceFolders[0];
  return folder ? folder.uri.toString() : null;
}

function didOpenParams(document) {
  return {
    textDocument: {
      uri: documentUri(document),
      languageId: document.languageId,
      version: document.version,
      text: document.getText()
    }
  };
}

function reportMissingExecutable(executable) {
  unavailable = true;
  if (missingExecutableReported) {
    return;
  }
  missingExecutableReported = true;
  logOutput(`Turtly executable not found: ${executable}`);
  logOutput('Set `turtly.executablePath` to the full path of your Turtly executable.');
  vscode.window.showWarningMessage(
    'Turtly executable not found. Set `turtly.executablePath` to enable diagnostics, language features, and debugging.'
  );
}

function applyDiagnostics(params) {
  if (!diagnostics) {
    return;
  }
  let uri;
  try {
    uri = vscode.Uri.parse(params.uri);
  } catch (error) {
    return;
  }
  if (!diagnosticsEnabled()) {
    diagnostics.delete(uri);
    return;
  }
  const items = (params.diagnostics || []).map(diagnosticFromLsp);
  diagnostics.set(uri, items);
}

function stopServer() {
  serverGeneration += 1;
  serverInitialized = false;
  clientPromise = null;
  const active = client;
  const child = serverProcess;
  client = null;
  serverProcess = null;
  if (active) {
    try {
      active.sendNotification('exit', null);
    } catch (error) {
      void error;
    }
    active.abort(new Error('The Turtly language server was stopped.'));
  }
  if (child) {
    try {
      child.kill();
    } catch (error) {
      void error;
    }
  }
}

function notifyServer(method, params) {
  if (!client || !serverInitialized) {
    return;
  }
  client.sendNotification(method, params);
}

async function startClient() {
  const generation = ++serverGeneration;
  const settings = configuration();
  const executable = resolveExecutable(settings.get('executablePath', 'turtly'));
  let child;
  try {
    child = cp.spawn(executable, LSP_ARGS, {
      stdio: ['pipe', 'pipe', 'pipe'],
      windowsHide: true
    });
  } catch (error) {
    unavailable = true;
    if (error && error.code === 'ENOENT') {
      reportMissingExecutable(executable);
    } else {
      logOutput(`Could not start the Turtly language server: ${error.message}`);
    }
    return null;
  }
  const lsp = new LspClient((data) => {
    if (child.stdin && !child.stdin.destroyed) {
      child.stdin.write(data);
    }
  }, {
    onError: (error) => logOutput(`Language server connection error: ${error.message}`)
  });
  client = lsp;
  serverProcess = child;
  serverInitialized = false;
  lsp.onNotification('textDocument/publishDiagnostics', (params) => applyDiagnostics(params));
  child.stdout.on('data', (chunk) => lsp.feed(chunk));
  child.stderr.on('data', (chunk) => {
    const text = chunk.toString().trim();
    if (text) {
      logOutput(text);
    }
  });
  child.stdin.on('error', (error) => lsp.abort(error));
  child.on('error', (error) => {
    lsp.abort(error);
    if (generation !== serverGeneration || client !== lsp) {
      return;
    }
    client = null;
    serverProcess = null;
    serverInitialized = false;
    unavailable = true;
    if (error && error.code === 'ENOENT') {
      reportMissingExecutable(executable);
    } else {
      logOutput(`Could not start the Turtly language server: ${error.message}`);
    }
  });
  child.on('exit', (code, signal) => {
    lsp.abort(new Error('The Turtly language server stopped.'));
    if (generation !== serverGeneration || client !== lsp) {
      return;
    }
    client = null;
    serverProcess = null;
    serverInitialized = false;
    unavailable = true;
    logOutput(`Turtly language server stopped unexpectedly (${signal || `exit ${code}`}). Run "Turtly: Restart Language Server" after checking \`turtly.executablePath\`.`);
  });

  try {
    await lsp.sendRequest('initialize', {
      processId: process.pid,
      rootUri: workspaceRootUri(),
      capabilities: {
        workspace: {
          configuration: false,
          workspaceFolders: false
        },
        textDocument: {
          synchronization: {
            dynamicRegistration: false,
            didSave: true
          },
          completion: {
            completionItem: {
              snippetSupport: false,
              documentationFormat: ['markdown', 'plaintext']
            }
          },
          hover: {
            contentFormat: ['markdown', 'plaintext']
          },
          signatureHelp: {
            signatureInformation: {
              documentationFormat: ['markdown', 'plaintext']
            }
          },
          publishDiagnostics: {
            relatedInformation: false
          },
          documentSymbol: {
            hierarchicalDocumentSymbolSupport: true
          },
          foldingRange: {
            lineFoldingOnly: true
          },
          codeAction: {
            codeActionLiteralSupport: {
              codeActionKind: {
                valueSet: ['quickfix']
              }
            }
          },
          rename: {
            prepareSupport: true
          }
        }
      }
    });
    if (generation !== serverGeneration || client !== lsp) {
      return null;
    }
    lsp.sendNotification('initialized', {});
    for (const document of vscode.workspace.textDocuments) {
      if (isTurtlyDocument(document) && !document.isClosed) {
        lsp.sendNotification('textDocument/didOpen', didOpenParams(document));
      }
    }
    serverInitialized = true;
    return lsp;
  } catch (error) {
    if (generation === serverGeneration && client === lsp) {
      client = null;
      serverProcess = null;
      serverInitialized = false;
      unavailable = true;
      if (error && error.code === 'ENOENT') {
        reportMissingExecutable(executable);
      } else {
        logOutput(`Could not start the Turtly language server: ${error.message}`);
      }
    }
    return null;
  }
}

function ensureClient() {
  if (unavailable) {
    return Promise.resolve(null);
  }
  if (!clientPromise) {
    clientPromise = startClient().catch((error) => {
      unavailable = true;
      logOutput(`Could not start the Turtly language server: ${error.message}`);
      return null;
    });
  }
  return clientPromise;
}

async function requestOrThrow(method, params) {
  const active = await ensureClient();
  if (!active) {
    throw new Error('The Turtly language server is not running. Set `turtly.executablePath` and run "Turtly: Restart Language Server".');
  }
  return active.sendRequest(method, params);
}

async function request(method, params) {
  try {
    return await requestOrThrow(method, params);
  } catch (error) {
    if (error && error.code !== -32601) {
      logOutput(`${method}: ${error.message}`);
    }
    return null;
  }
}

function restartServer() {
  stopServer();
  unavailable = false;
  missingExecutableReported = false;
  return ensureClient();
}

class TurtlyCompletionProvider {
  async provideCompletionItems(document, position) {
    const result = await request('textDocument/completion', documentPositionParams(document, position));
    if (!result) {
      return null;
    }
    const entries = Array.isArray(result) ? result : result.items || [];
    const items = entries.map((entry) => {
      const item = new vscode.CompletionItem(
        entry.label,
        normalizedKind(entry.kind, vscode.CompletionItemKind.Text)
      );
      const documentation = markdownDocumentation(entry.documentation);
      if (documentation) {
        item.documentation = documentation;
      }
      if (entry.detail) {
        item.detail = entry.detail;
      }
      if (entry.textEdit) {
        item.range = rangeFromLsp(entry.textEdit.range);
        item.insertText = entry.textEdit.newText;
      } else if (entry.insertText) {
        item.insertText = entry.insertText;
      }
      item.filterText = entry.filterText || entry.label;
      item.sortText = entry.sortText || entry.label;
      return item;
    });
    return new vscode.CompletionList(items, false);
  }
}

class TurtlyHoverProvider {
  async provideHover(document, position) {
    const result = await request('textDocument/hover', documentPositionParams(document, position));
    if (!result) {
      return null;
    }
    const markdown = markdownDocumentation(result.contents) || new vscode.MarkdownString('');
    if (result.range) {
      return new vscode.Hover(markdown, rangeFromLsp(result.range));
    }
    return new vscode.Hover(markdown);
  }
}

class TurtlySignatureHelpProvider {
  async provideSignatureHelp(document, position) {
    const result = await request('textDocument/signatureHelp', documentPositionParams(document, position));
    if (!result) {
      return null;
    }
    const help = new vscode.SignatureHelp();
    help.activeSignature = result.activeSignature || 0;
    help.activeParameter = result.activeParameter || 0;
    help.signatures = (result.signatures || []).map((signature) => {
      const info = new vscode.SignatureInformation(
        signature.label,
        markdownDocumentation(signature.documentation)
      );
      info.parameters = (signature.parameters || []).map((parameter) =>
        new vscode.ParameterInformation(parameter.label, markdownDocumentation(parameter.documentation)));
      return info;
    });
    return help;
  }
}

class TurtlyDefinitionProvider {
  async provideDefinition(document, position) {
    const result = await request('textDocument/definition', documentPositionParams(document, position));
    if (!result) {
      return null;
    }
    const entries = Array.isArray(result) ? result : [result];
    const locations = entries.map(locationFromLsp).filter(Boolean);
    return locations.length > 0 ? locations : null;
  }
}

class TurtlyReferenceProvider {
  async provideReferences(document, position, context) {
    const params = documentPositionParams(document, position);
    params.context = { includeDeclaration: Boolean(context && context.includeDeclaration) };
    const result = await request('textDocument/references', params);
    if (!Array.isArray(result)) {
      return [];
    }
    return result.map(locationFromLsp).filter(Boolean);
  }
}

class TurtlyRenameProvider {
  async prepareRename(document, position) {
    const result = await requestOrThrow('textDocument/prepareRename', documentPositionParams(document, position));
    if (!result) {
      return null;
    }
    const range = result.range ? rangeFromLsp(result.range) : rangeFromLsp(result);
    return { range, placeholder: result.placeholder || '' };
  }

  async provideRenameEdits(document, position, newName) {
    const params = documentPositionParams(document, position);
    params.newName = newName;
    const result = await requestOrThrow('textDocument/rename', params);
    if (!result) {
      return null;
    }
    return workspaceEditFromLsp(result);
  }
}

class TurtlyHighlightProvider {
  async provideDocumentHighlights(document, position) {
    const result = await request('textDocument/documentHighlight', documentPositionParams(document, position));
    if (!Array.isArray(result)) {
      return [];
    }
    return result.map((entry) => new vscode.DocumentHighlight(
      rangeFromLsp(entry.range),
      normalizedKind(entry.kind, vscode.DocumentHighlightKind.Text)
    ));
  }
}

class TurtlyDocumentSymbolProvider {
  async provideDocumentSymbols(document) {
    const result = await request('textDocument/documentSymbol', {
      textDocument: { uri: documentUri(document) }
    });
    if (!Array.isArray(result)) {
      return [];
    }
    return result.map(symbolFromLsp);
  }
}

class TurtlyFoldingRangeProvider {
  async provideFoldingRanges(document) {
    const result = await request('textDocument/foldingRange', {
      textDocument: { uri: documentUri(document) }
    });
    if (!Array.isArray(result)) {
      return [];
    }
    return result.map((range) =>
      new vscode.FoldingRange(range.startLine, range.endLine, vscode.FoldingRangeKind.Region));
  }
}

class TurtlyCodeActionProvider {
  async provideCodeActions(document, range, context) {
    const params = {
      textDocument: { uri: documentUri(document) },
      range: rangeToLsp(range),
      context: {
        diagnostics: (context ? context.diagnostics : []).map(diagnosticToLsp)
      }
    };
    if (context && context.only) {
      params.context.only = [context.only];
    }
    const result = await request('textDocument/codeAction', params);
    if (!Array.isArray(result)) {
      return [];
    }
    const actions = [];
    for (const entry of result) {
      const action = new vscode.CodeAction(entry.title || 'Turtly quick fix', vscode.CodeActionKind.QuickFix);
      if (entry.isPreferred) {
        action.isPreferred = true;
      }
      if (entry.edit) {
        action.edit = workspaceEditFromLsp(entry.edit);
      }
      if (Array.isArray(entry.diagnostics)) {
        action.diagnostics = entry.diagnostics.map(diagnosticFromLsp);
      }
      actions.push(action);
    }
    return actions;
  }
}

class TurtlyFormattingProvider {
  async provideDocumentFormattingEdits(document, options) {
    const result = await request('textDocument/formatting', {
      textDocument: { uri: documentUri(document) },
      options: {
        tabSize: options && options.tabSize ? options.tabSize : 4,
        insertSpaces: options && options.insertSpaces !== undefined ? options.insertSpaces : true
      }
    });
    if (!Array.isArray(result)) {
      return [];
    }
    return result.map((edit) => vscode.TextEdit.replace(rangeFromLsp(edit.range), edit.newText || ''));
  }
}

class TurtlyConfigurationProvider {
  async resolveDebugConfiguration(folder, config) {
    const resolved = Object.assign({}, config || {});
    const editor = vscode.window.activeTextEditor;
    const activeDocument = editor && isTurtlyDocument(editor.document) && !editor.document.isUntitled
      ? editor.document
      : null;
    const activePath = activeDocument ? activeDocument.uri.fsPath : undefined;
    if (!resolved.type) {
      resolved.type = 'turtly';
    }
    if (!resolved.request) {
      resolved.request = 'launch';
    }
    if (!resolved.name) {
      resolved.name = 'Turtly: Debug Current File';
    }
    let program = resolved.program;
    if (!program) {
      if (!activePath) {
        vscode.window.showErrorMessage('Open a Turtly (.trtl) file or set "program" in launch.json.');
        return undefined;
      }
      program = activePath;
    } else if (typeof program === 'string') {
      program = program.replace(/\$\{file\}/g, activePath || program);
    }
    if (typeof program !== 'string' || program.includes('${file}')) {
      vscode.window.showErrorMessage('Open a Turtly (.trtl) file or set "program" in launch.json.');
      return undefined;
    }
    if (path.extname(program).toLowerCase() !== '.trtl') {
      vscode.window.showErrorMessage('Turtly debugging needs a .trtl file.');
      return undefined;
    }
    if (activeDocument && activeDocument.uri.fsPath === program && activeDocument.isDirty) {
      const saved = await activeDocument.save();
      if (!saved) {
        vscode.window.showErrorMessage('The file could not be saved, so it was not debugged.');
        return undefined;
      }
    }
    resolved.program = program;
    return resolved;
  }
}

class TurtlyDebugAdapterDescriptorFactory {
  createDebugAdapterDescriptor(session) {
    const settings = session && session.workspaceFolder
      ? vscode.workspace.getConfiguration('turtly', session.workspaceFolder.uri)
      : configuration();
    const executable = resolveExecutable(settings.get('executablePath', 'turtly'));
    return new vscode.DebugAdapterExecutable(executable, DAP_ARGS);
  }

  dispose() {
    return undefined;
  }
}

function activate(context) {
  diagnostics = vscode.languages.createDiagnosticCollection('turtly');
  context.subscriptions.push(diagnostics);
  context.subscriptions.push(ensureOutput());
  context.subscriptions.push(
    vscode.commands.registerCommand('turtly.runFile', () => runOnCurrentFile('run')),
    vscode.commands.registerCommand('turtly.checkFile', () => runOnCurrentFile('check')),
    vscode.commands.registerCommand('turtly.showOutput', () => ensureOutput().show(true)),
    vscode.commands.registerCommand('turtly.restartServer', () => restartServer()),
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
    vscode.languages.registerDocumentFormattingEditProvider('turtly', new TurtlyFormattingProvider()),
    vscode.debug.registerDebugConfigurationProvider('turtly', new TurtlyConfigurationProvider()),
    vscode.debug.registerDebugAdapterDescriptorFactory('turtly', new TurtlyDebugAdapterDescriptorFactory()),
    vscode.workspace.onDidOpenTextDocument((document) => {
      if (isTurtlyDocument(document)) {
        notifyServer('textDocument/didOpen', didOpenParams(document));
      }
    }),
    vscode.workspace.onDidChangeTextDocument((event) => {
      const document = event.document;
      if (!isTurtlyDocument(document)) {
        return;
      }
      notifyServer('textDocument/didChange', {
        textDocument: { uri: documentUri(document), version: document.version },
        contentChanges: [{ text: document.getText() }]
      });
    }),
    vscode.workspace.onDidSaveTextDocument((document) => {
      if (isTurtlyDocument(document)) {
        notifyServer('textDocument/didSave', { textDocument: { uri: documentUri(document) } });
      }
    }),
    vscode.workspace.onDidCloseTextDocument((document) => {
      if (!isTurtlyDocument(document)) {
        return;
      }
      const uri = documentUri(document);
      notifyServer('textDocument/didClose', { textDocument: { uri } });
      if (diagnostics) {
        diagnostics.delete(vscode.Uri.parse(uri));
      }
    }),
    vscode.workspace.onDidChangeConfiguration((event) => {
      if (!event.affectsConfiguration('turtly')) {
        return;
      }
      missingExecutableReported = false;
      if (!diagnosticsEnabled() && diagnostics) {
        diagnostics.clear();
      }
      if (
        event.affectsConfiguration('turtly.executablePath')
        || event.affectsConfiguration('turtly.diagnostics.enabled')
        || unavailable
      ) {
        restartServer();
      }
    })
  );
  ensureClient();
}

function deactivate() {
  stopServer();
}

module.exports = {
  activate,
  deactivate,
  buildCommand,
  resolveExecutable
};
