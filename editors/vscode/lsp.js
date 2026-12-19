'use strict';

const { Buffer } = require('buffer');

function encodeMessage(message) {
  const body = Buffer.from(JSON.stringify(message), 'utf8');
  const header = Buffer.from(`Content-Length: ${body.length}\r\n\r\n`, 'ascii');
  return Buffer.concat([header, body]);
}

class MessageReader {
  constructor(onMessage) {
    this.onMessage = onMessage;
    this.buffer = Buffer.alloc(0);
  }

  push(chunk) {
    const data = Buffer.isBuffer(chunk) ? chunk : Buffer.from(chunk);
    this.buffer = Buffer.concat([this.buffer, data]);
    while (true) {
      const headerEnd = this.buffer.indexOf('\r\n\r\n');
      if (headerEnd === -1) {
        return;
      }
      const header = this.buffer.slice(0, headerEnd).toString('ascii');
      let length = null;
      for (const line of header.split('\r\n')) {
        const separator = line.indexOf(':');
        if (separator === -1) {
          continue;
        }
        if (line.slice(0, separator).trim().toLowerCase() === 'content-length') {
          length = Number.parseInt(line.slice(separator + 1).trim(), 10);
        }
      }
      if (!Number.isInteger(length) || length < 0) {
        throw new Error('LSP message is missing a Content-Length header.');
      }
      const total = headerEnd + 4 + length;
      if (this.buffer.length < total) {
        return;
      }
      const body = this.buffer.slice(headerEnd + 4, total).toString('utf8');
      this.buffer = this.buffer.slice(total);
      let message;
      try {
        message = JSON.parse(body);
      } catch (error) {
        throw new Error(`LSP message body is not valid JSON: ${error.message}`);
      }
      this.onMessage(message);
    }
  }
}

class LspClient {
  constructor(write, options) {
    if (typeof write !== 'function') {
      throw new TypeError('LspClient needs a write function.');
    }
    const settings = options || {};
    this.write = write;
    this.onError = typeof settings.onError === 'function' ? settings.onError : () => {};
    this.pending = new Map();
    this.notificationHandlers = new Map();
    this.requestHandlers = new Map();
    this.nextId = 1;
    this.closed = false;
    this.reader = new MessageReader((message) => this.handleMessage(message));
  }

  sendNotification(method, params) {
    if (this.closed) {
      return;
    }
    const message = { jsonrpc: '2.0', method };
    if (params !== undefined) {
      message.params = params;
    }
    try {
      this.write(encodeMessage(message));
    } catch (error) {
      this.reportError(error);
    }
  }

  sendRequest(method, params) {
    if (this.closed) {
      return Promise.reject(new Error('The language server connection is closed.'));
    }
    const id = this.nextId;
    this.nextId += 1;
    const message = { jsonrpc: '2.0', id, method };
    if (params !== undefined) {
      message.params = params;
    }
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject, method });
      try {
        this.write(encodeMessage(message));
      } catch (error) {
        this.pending.delete(id);
        reject(error);
      }
    });
  }

  onNotification(method, handler) {
    this.notificationHandlers.set(method, handler);
  }

  onRequest(method, handler) {
    this.requestHandlers.set(method, handler);
  }

  feed(chunk) {
    try {
      this.reader.push(chunk);
    } catch (error) {
      this.reportError(error);
      this.abort(error);
    }
  }

  abort(error) {
    const failure = error instanceof Error ? error : new Error(String(error));
    if (!this.closed) {
      this.closed = true;
    }
    const pending = Array.from(this.pending.values());
    this.pending.clear();
    for (const entry of pending) {
      entry.reject(failure);
    }
  }

  reportError(error) {
    try {
      this.onError(error instanceof Error ? error : new Error(String(error)));
    } catch (ignored) {
      void ignored;
    }
  }

  handleMessage(message) {
    if (!message || typeof message !== 'object') {
      return;
    }
    if (message.id !== undefined && typeof message.method === 'string') {
      this.handleServerRequest(message);
      return;
    }
    if (message.id !== undefined) {
      const pending = this.pending.get(message.id);
      if (!pending) {
        return;
      }
      this.pending.delete(message.id);
      if (message.error) {
        const error = new Error(message.error.message || `LSP request ${pending.method} failed.`);
        error.code = message.error.code;
        error.data = message.error.data;
        pending.reject(error);
      } else {
        pending.resolve(message.result === undefined ? null : message.result);
      }
      return;
    }
    if (typeof message.method === 'string') {
      const handler = this.notificationHandlers.get(message.method);
      if (!handler) {
        return;
      }
      Promise.resolve()
        .then(() => handler(message.params))
        .catch((error) => this.reportError(error));
    }
  }

  handleServerRequest(message) {
    const handler = this.requestHandlers.get(message.method);
    const reply = (response) => {
      try {
        this.write(encodeMessage(Object.assign({ jsonrpc: '2.0', id: message.id }, response)));
      } catch (error) {
        this.reportError(error);
      }
    };
    if (!handler) {
      reply({ error: { code: -32601, message: `Unknown client method ${message.method}.` } });
      return;
    }
    Promise.resolve()
      .then(() => handler(message.params))
      .then((result) => reply({ result: result === undefined ? null : result }))
      .catch((error) => reply({
        error: {
          code: -32603,
          message: error && error.message ? error.message : String(error)
        }
      }));
  }
}

module.exports = {
  encodeMessage,
  MessageReader,
  LspClient
};
