'use strict';

const assert = require('assert');
const cp = require('child_process');
const { encodeMessage, MessageReader, LspClient } = require('../lsp.js');

function flush() {
  return new Promise((resolve) => setImmediate(resolve));
}

function decodeAll(chunks) {
  const messages = [];
  const reader = new MessageReader((message) => messages.push(message));
  for (const chunk of chunks) {
    reader.push(chunk);
  }
  return messages;
}

const tests = [];

function test(name, callback) {
  tests.push({ name, callback });
}

test('framing encodes and parses split and combined messages', () => {
  const first = encodeMessage({ jsonrpc: '2.0', id: 1, method: 'initialize', params: {} });
  const second = encodeMessage({ jsonrpc: '2.0', method: 'initialized', params: {} });
  const messages = [];
  const reader = new MessageReader((message) => messages.push(message));
  reader.push(first.slice(0, 8));
  reader.push(first.slice(8, 24));
  reader.push(Buffer.concat([first.slice(24), second]));
  assert.deepStrictEqual(messages, [
    { jsonrpc: '2.0', id: 1, method: 'initialize', params: {} },
    { jsonrpc: '2.0', method: 'initialized', params: {} }
  ]);
});

test('framing rejects missing headers and invalid JSON', () => {
  const badHeader = new MessageReader(() => {});
  assert.throws(() => badHeader.push(Buffer.from('X-Test: 1\r\n\r\n{}')), /Content-Length/);
  const badBody = new MessageReader(() => {});
  assert.throws(
    () => badBody.push(Buffer.from('Content-Length: 4\r\n\r\nnope')),
    /valid JSON/
  );
});

test('client matches responses, errors, notifications, and server requests', async () => {
  const written = [];
  const errors = [];
  const client = new LspClient((chunk) => written.push(chunk), {
    onError: (error) => errors.push(error)
  });
  const notifications = [];
  client.onNotification('textDocument/publishDiagnostics', (params) => notifications.push(params));
  client.onRequest('workspace/configuration', async (params) => ({
    count: params.items.length
  }));

  const initialized = client.sendRequest('initialize', { rootUri: null });
  await flush();
  const sent = decodeAll(written);
  assert.strictEqual(sent[0].method, 'initialize');
  assert.strictEqual(sent[0].id, 1);
  client.feed(encodeMessage({ jsonrpc: '2.0', id: 1, result: { capabilities: { hoverProvider: true } } }));
  const response = await initialized;
  assert.strictEqual(response.capabilities.hoverProvider, true);

  const failed = client.sendRequest('textDocument/rename', {});
  await flush();
  client.feed(encodeMessage({
    jsonrpc: '2.0',
    id: 2,
    error: { code: -32602, message: 'bad name' }
  }));
  await assert.rejects(failed, (error) => error.code === -32602 && error.message === 'bad name');

  client.feed(encodeMessage({
    jsonrpc: '2.0',
    method: 'textDocument/publishDiagnostics',
    params: { uri: 'file:///tmp/a.trtl', diagnostics: [] }
  }));
  await flush();
  assert.deepStrictEqual(notifications, [{ uri: 'file:///tmp/a.trtl', diagnostics: [] }]);

  written.length = 0;
  client.feed(encodeMessage({
    jsonrpc: '2.0',
    id: 90,
    method: 'workspace/configuration',
    params: { items: [{ section: 'turtly' }] }
  }));
  await flush();
  let replies = decodeAll(written);
  assert.strictEqual(replies[0].id, 90);
  assert.deepStrictEqual(replies[0].result, { count: 1 });

  written.length = 0;
  client.feed(encodeMessage({ jsonrpc: '2.0', id: 91, method: 'unknown/method' }));
  await flush();
  replies = decodeAll(written);
  assert.strictEqual(replies[0].error.code, -32601);

  const pending = client.sendRequest('textDocument/hover', {});
  client.abort(new Error('server stopped'));
  await assert.rejects(pending, /server stopped/);
  await assert.rejects(client.sendRequest('textDocument/hover', {}), /closed/);
  client.sendNotification('exit', null);
  assert.strictEqual(errors.length, 0);
});

test('client reports malformed frames through onError', () => {
  const errors = [];
  const client = new LspClient(() => {}, { onError: (error) => errors.push(error) });
  client.feed(Buffer.from('Content-Length: 3\r\n\r\nbad'));
  assert.strictEqual(errors.length, 1);
  assert.ok(errors[0].message.includes('valid JSON'));
});

test('client talks to the real turtly lsp server when TURTLY_BIN is set', async () => {
  const binary = process.env.TURTLY_BIN;
  if (!binary) {
    return;
  }
  const child = cp.spawn(binary, ['lsp', '--stdio'], {
    stdio: ['pipe', 'pipe', 'pipe'],
    windowsHide: true
  });
  let stderr = '';
  child.stderr.on('data', (chunk) => {
    stderr += chunk.toString();
  });
  const client = new LspClient((data) => {
    if (!child.stdin.destroyed) {
      child.stdin.write(data);
    }
  });
  const exited = new Promise((resolve, reject) => {
    child.on('exit', (code) => resolve(code));
    child.on('error', reject);
  });
  child.stdout.on('data', (chunk) => client.feed(chunk));
  child.stdin.on('error', (error) => client.abort(error));
  const initialized = await client.sendRequest('initialize', {
    processId: process.pid,
    rootUri: null,
    capabilities: {}
  });
  assert.ok(initialized.capabilities.textDocumentSync !== undefined || initialized.capabilities.hoverProvider !== undefined);
  client.sendNotification('initialized', {});
  const uri = 'file:///tmp/turtly-extension-test.trtl';
  client.sendNotification('textDocument/didOpen', {
    textDocument: {
      uri,
      languageId: 'turtly',
      version: 1,
      text: 'output.\n'
    }
  });
  const completion = await client.sendRequest('textDocument/completion', {
    textDocument: { uri },
    position: { line: 0, character: 7 }
  });
  const entries = Array.isArray(completion) ? completion : completion.items;
  assert.ok(entries.some((entry) => entry.label === 'nl'), `got: ${entries.map((entry) => entry.label)}`);
  const shutdown = await client.sendRequest('shutdown', null);
  assert.strictEqual(shutdown, null);
  client.sendNotification('exit', null);
  const code = await exited;
  assert.strictEqual(code, 0, `stderr: ${stderr}`);
});

async function main() {
  for (const entry of tests) {
    try {
      await entry.callback();
      console.log('ok ' + entry.name);
    } catch (error) {
      console.error('not ok ' + entry.name);
      process.exitCode = 1;
      throw error;
    }
  }
  console.log('all LSP client tests passed');
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
