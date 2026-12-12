const fs = require('fs');
const path = require('path');
const os = require('os');
const vscode = require('vscode');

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

function activate(context) {
  context.subscriptions.push(
    vscode.commands.registerCommand('turtly.runFile', () => runOnCurrentFile('run')),
    vscode.commands.registerCommand('turtly.checkFile', () => runOnCurrentFile('check'))
  );
}

function deactivate() {}

module.exports = {
  activate,
  deactivate,
  buildCommand,
  resolveExecutable
};
