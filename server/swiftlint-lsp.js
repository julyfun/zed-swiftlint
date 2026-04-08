#!/usr/bin/env node

const { spawn } = require("node:child_process");
const { fileURLToPath } = require("node:url");

let shutdownRequested = false;
let msgBuffer = Buffer.alloc(0);

const documents = new Map();
const pendingLintTimers = new Map();

const state = {
  strict: false,
  additionalParameters: [],
};

function log(message, type = 3) {
  send({ jsonrpc: "2.0", method: "window/logMessage", params: { type, message } });
}

function send(payload) {
  const body = Buffer.from(JSON.stringify(payload), "utf8");
  const header = Buffer.from(`Content-Length: ${body.length}\r\n\r\n`, "utf8");
  process.stdout.write(Buffer.concat([header, body]));
}

function sendResponse(id, result) {
  send({ jsonrpc: "2.0", id, result });
}

function sendError(id, code, message) {
  send({ jsonrpc: "2.0", id, error: { code, message } });
}

function publishDiagnostics(uri, diagnostics) {
  send({
    jsonrpc: "2.0",
    method: "textDocument/publishDiagnostics",
    params: { uri, diagnostics },
  });
}

function uriToPath(uri) {
  try {
    if (!uri || !uri.startsWith("file://")) return null;
    return fileURLToPath(uri);
  } catch {
    return null;
  }
}

function parseInitOptions(options) {
  const cfg = options && options.swiftlint ? options.swiftlint : (options || {});
  if (typeof cfg.strict === "boolean") {
    state.strict = cfg.strict;
  }
  if (Array.isArray(cfg.additionalParameters)) {
    state.additionalParameters = cfg.additionalParameters.filter((item) => typeof item === "string");
  }
}

function makeSwiftLintArgs(filePath) {
  const args = ["lint", "--quiet"];
  if (state.strict) {
    args.push("--strict");
  }
  args.push(...state.additionalParameters);
  args.push("--reporter", "json", "--use-stdin");
  if (filePath) {
    args.push(filePath);
  }
  return args;
}

function toSeverity(severity) {
  if (severity === "Error") return 1;
  if (severity === "Warning") return 2;
  return 3;
}

function toDiagnostic(issue) {
  const line = Math.max((issue.line || 1) - 1, 0);
  const col1 = issue.character == null ? 0 : Math.max(issue.character - 1, 0);
  return {
    range: {
      start: { line, character: col1 },
      end: { line, character: col1 + 1 },
    },
    severity: toSeverity(issue.severity),
    source: "swiftlint",
    code: issue.rule_id,
    message: `${issue.reason} (${issue.rule_id})`,
  };
}

function runSwiftLint(document) {
  const filePath = uriToPath(document.uri);
  if (!filePath) {
    return;
  }

  const args = makeSwiftLintArgs(filePath);
  const child = spawn("swiftlint", args, {
    cwd: process.cwd(),
    stdio: ["pipe", "pipe", "pipe"],
  });

  let stdout = "";
  let stderr = "";

  child.stdout.on("data", (chunk) => {
    stdout += chunk.toString("utf8");
  });

  child.stderr.on("data", (chunk) => {
    stderr += chunk.toString("utf8");
  });

  child.on("error", (err) => {
    log(`SwiftLint failed to start: ${err.message}`, 1);
    publishDiagnostics(document.uri, []);
  });

  child.on("close", () => {
    if (!stdout.trim()) {
      if (stderr.trim()) {
        log(`SwiftLint stderr: ${stderr.trim()}`, 2);
      }
      publishDiagnostics(document.uri, []);
      return;
    }

    try {
      const parsed = JSON.parse(stdout);
      const diagnostics = Array.isArray(parsed) ? parsed.map(toDiagnostic) : [];
      publishDiagnostics(document.uri, diagnostics);
    } catch (err) {
      log(`Failed to parse SwiftLint JSON: ${err.message}`, 1);
      publishDiagnostics(document.uri, []);
    }
  });

  child.stdin.end(document.text);
}

function scheduleLint(document, delayMs = 250) {
  const existing = pendingLintTimers.get(document.uri);
  if (existing) {
    clearTimeout(existing);
  }
  const timer = setTimeout(() => {
    pendingLintTimers.delete(document.uri);
    runSwiftLint(document);
  }, delayMs);
  pendingLintTimers.set(document.uri, timer);
}

function relintAllDocuments() {
  for (const document of documents.values()) {
    scheduleLint(document, 0);
  }
}

function onNotification(method, params) {
  if (method === "textDocument/didOpen") {
    const doc = params.textDocument;
    documents.set(doc.uri, {
      uri: doc.uri,
      text: doc.text || "",
      languageId: doc.languageId,
      version: doc.version,
    });
    const opened = documents.get(doc.uri);
    if (opened) {
      runSwiftLint(opened);
    }
    return;
  }

  if (method === "textDocument/didChange") {
    const uri = params.textDocument.uri;
    const current = documents.get(uri);
    if (!current) return;

    const changes = params.contentChanges || [];
    if (changes.length > 0) {
      const last = changes[changes.length - 1];
      if (typeof last.text === "string") {
        current.text = last.text;
      }
    }
    current.version = params.textDocument.version;
    scheduleLint(current);
    return;
  }

  if (method === "textDocument/didSave") {
    const uri = params.textDocument.uri;
    const current = documents.get(uri);
    if (!current) return;

    const timer = pendingLintTimers.get(uri);
    if (timer) {
      clearTimeout(timer);
      pendingLintTimers.delete(uri);
    }

    if (typeof params.text === "string") {
      current.text = params.text;
    }
    runSwiftLint(current);
    return;
  }

  if (method === "textDocument/didClose") {
    const uri = params.textDocument.uri;
    documents.delete(uri);
    const timer = pendingLintTimers.get(uri);
    if (timer) {
      clearTimeout(timer);
      pendingLintTimers.delete(uri);
    }
    publishDiagnostics(uri, []);
    return;
  }

  if (method === "workspace/didChangeConfiguration") {
    parseInitOptions((params && params.settings) || {});
    relintAllDocuments();
    return;
  }

  if (method === "exit") {
    process.exit(shutdownRequested ? 0 : 1);
  }
}

function onRequest(id, method, params) {
  if (method === "initialize") {
    parseInitOptions(params.initializationOptions || {});
    sendResponse(id, {
      capabilities: {
        textDocumentSync: {
          openClose: true,
          change: 1,
          save: {
            includeText: true,
          },
        },
      },
      serverInfo: {
        name: "swiftlint-lsp",
        version: "0.1.0",
      },
    });
    return;
  }

  if (method === "shutdown") {
    shutdownRequested = true;
    sendResponse(id, null);
    return;
  }

  if (method === "workspace/executeCommand") {
    sendResponse(id, null);
    return;
  }

  sendError(id, -32601, `Method not found: ${method}`);
}

function handleMessage(message) {
  if (message.id !== undefined) {
    onRequest(message.id, message.method, message.params || {});
  } else {
    onNotification(message.method, message.params || {});
  }
}

function parseIncoming() {
  while (true) {
    const marker = msgBuffer.indexOf("\r\n\r\n");
    if (marker === -1) return;

    const header = msgBuffer.slice(0, marker).toString("utf8");
    const contentLengthLine = header
      .split("\r\n")
      .find((line) => line.toLowerCase().startsWith("content-length:"));

    if (!contentLengthLine) {
      msgBuffer = Buffer.alloc(0);
      return;
    }

    const contentLength = parseInt(contentLengthLine.split(":")[1].trim(), 10);
    const total = marker + 4 + contentLength;
    if (msgBuffer.length < total) return;

    const body = msgBuffer.slice(marker + 4, total).toString("utf8");
    msgBuffer = msgBuffer.slice(total);

    try {
      handleMessage(JSON.parse(body));
    } catch (err) {
      log(`Failed to parse message: ${err.message}`, 1);
    }
  }
}

process.stdin.on("data", (chunk) => {
  msgBuffer = Buffer.concat([msgBuffer, chunk]);
  parseIncoming();
});

process.stdin.on("end", () => {
  process.exit(0);
});

log("swiftlint-lsp started", 4);
