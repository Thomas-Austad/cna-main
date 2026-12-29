#!/usr/bin/env node
import { randomBytes } from "node:crypto";
import { execFile } from "node:child_process";
import { createServer } from "node:http";
import { promisify } from "node:util";
import { mkdtemp, open, readFile, realpath, rm, stat } from "node:fs/promises";
import { tmpdir } from "node:os";
import { extname, join, resolve, sep } from "node:path";
import { applyAndRefresh, sameHotseatBinding, bridgeResponseStatus } from "./local_hotseat_bridge_state.mjs";

const runFile = promisify(execFile);
const MAX_BODY_BYTES = 8192;
const MAX_OUTPUT_BYTES = 1024 * 1024;
const allowedModes = new Set(["land-only", "land-air", "land-logistics", "land-air-logistics"]);
const allowedOperations = new Set([
  "axis-free-opening-placement",
  "cw-free-opening-placement",
  "saharan-opening-placement",
  "cairo-opening-placement",
  "alexandria-opening-placement",
  "supplemental-fixed-roster-confirmation",
  "opening-motorisation-confirmation",
  "opening-motorisation-distribution",
  "unattached-motorisation-placement",
  "opening-completion-confirmation",
  "first-line-truck-split",
  "first-line-truck-splits",
  "player-supply-group-location",
  "player-supply-group-distribution",
  "conditional-opening-reserve-choice",
  "opening-dummy-supply-group-location",
  "fixed-opening-unit-confirmation",
  "fixed-opening-group-confirmation",
]);

function fail(message) {
  throw new Error(message);
}

function parseArgs(values) {
  const result = {};
  for (let index = 0; index < values.length; index += 2) {
    const key = values[index];
    const value = values[index + 1];
    if (!key?.startsWith("--") || !value || Object.hasOwn(result, key)) fail("Invalid launcher arguments.");
    result[key] = value;
  }
  const required = ["--binary", "--save-dir", "--contract", "--scenario", "--mode", "--client-dist"];
  if (Object.keys(result).length !== required.length || required.some((key) => !Object.hasOwn(result, key))) {
    fail(`Expected exactly: ${required.join(" ")} <value>`);
  }
  return result;
}

function send(response, status, body, contentType = "application/json; charset=utf-8", headers = {}) {
  const bytes = Buffer.from(body);
  response.writeHead(status, {
    "Content-Type": contentType,
    "Content-Length": bytes.length,
    "Cache-Control": "no-store",
    "X-Content-Type-Options": "nosniff",
    "Referrer-Policy": "no-referrer",
    "Cross-Origin-Resource-Policy": "same-origin",
    ...headers,
  });
  response.end(bytes);
}

function json(response, status, value) {
  send(response, status, JSON.stringify(value));
}

function readJson(request) {
  const rawLength = request.headers["content-length"];
  if (!rawLength || !/^\d{1,5}$/.test(rawLength) || Number(rawLength) > MAX_BODY_BYTES) {
    fail("Request body is missing or too large.");
  }
  if (request.headers["transfer-encoding"] || !String(request.headers["content-type"] ?? "").toLowerCase().startsWith("application/json")) {
    fail("Only bounded JSON requests are accepted.");
  }
  return new Promise((resolveBody, rejectBody) => {
    const chunks = [];
    let length = 0;
    request.on("data", (chunk) => {
      length += chunk.length;
      if (length > MAX_BODY_BYTES) {
        rejectBody(new Error("Request body is too large."));
        request.destroy();
        return;
      }
      chunks.push(chunk);
    });
    request.on("end", () => {
      if (length !== Number(rawLength)) return rejectBody(new Error("Request length did not match."));
      try {
        resolveBody(JSON.parse(Buffer.concat(chunks).toString("utf8")));
      } catch {
        rejectBody(new Error("Request JSON is invalid."));
      }
    });
    request.on("error", rejectBody);
  });
}

function exactKeys(object, keys) {
  return object && typeof object === "object" && !Array.isArray(object)
    && Object.keys(object).sort().join("\0") === [...keys].sort().join("\0");
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  if (!allowedModes.has(args["--mode"]) || !/^[a-z0-9][a-z0-9:-]{0,127}$/.test(args["--scenario"])) fail("Invalid fixed scenario or mode.");
  const binary = await realpath(args["--binary"]);
  const saveDir = await realpath(args["--save-dir"]);
  const contract = await realpath(args["--contract"]);
  const clientRoot = await realpath(args["--client-dist"]);
  if (!(await stat(binary)).isFile() || !(await stat(contract)).isFile() || !(await stat(clientRoot)).isDirectory() || !(await stat(saveDir)).isDirectory()) fail("Launcher paths must name existing files and directories.");

  const nonce = randomBytes(32).toString("hex");
  const temporary = await mkdtemp(join(tmpdir(), "cna-local-hotseat-"));
  let serial = Promise.resolve();
  const listener = createServer(async (request, response) => {
    const host = request.headers.host;
    if (host !== expectedHost) return json(response, 403, { error: "Local host check failed." });
    const path = new URL(request.url ?? "/", `http://${expectedHost}`).pathname;
    if (path.startsWith("/api/")) {
      if (request.method !== "POST" || request.headers.origin !== origin || request.headers["sec-fetch-site"] !== "same-origin" || request.headers["x-cna-session"] !== nonce) {
        return json(response, 403, { error: "Local session check failed." });
      }
      const task = async () => {
        const body = await readJson(request);
        if (path === "/api/view") {
          if (!exactKeys(body, ["side"]) || !["axis", "cw"].includes(body.side)) fail("Choose an explicit side.");
          const result = await runFile(binary, ["session", "source-hotseat-view", "--save-dir", saveDir, "--contract", contract, "--scenario", args["--scenario"], "--mode", args["--mode"], "--viewer-side", body.side], { maxBuffer: MAX_OUTPUT_BYTES, windowsHide: true });
          return { view: JSON.parse(result.stdout) };
        }
        if (path === "/api/map-sheet") {
          if (!exactKeys(body,["side","sheet","session"]) || !["axis","cw"].includes(body.side) ||
              !["A","B","C","D","E","M"].includes(body.sheet) || !body.session ||
              !Number.isSafeInteger(body.session.store_version) || body.session.store_version<0 ||
              !/^sha256:[0-9a-f]{64}$/.test(body.session.snapshot_digest)) fail("Invalid read-only map request.");
          const result=await runFile(binary,["session","source-hotseat-map-sheet","--save-dir",saveDir,"--contract",contract,"--scenario",args["--scenario"],"--mode",args["--mode"],"--viewer-side",body.side,"--preview-target",body.sheet,"--expected-version",String(body.session.store_version),"--preview-digest",body.session.snapshot_digest],{maxBuffer:MAX_OUTPUT_BYTES,windowsHide:true});
          const map=JSON.parse(result.stdout);
          if(map.viewer_side!==body.side||map.sheet!==body.sheet||!sameHotseatBinding(map.session_binding,body.session)||map.execution_permitted!==false)fail("Map result binding differs.");
          return {map};
        }
        if (path === "/api/nearby") {
          if (!exactKeys(body,["side","unit","session","target"]) || !["axis","cw"].includes(body.side) ||
              typeof body.unit!=="string" || !/^unit:(?:it|cw):[a-z0-9-]+$/.test(body.unit) ||
              !body.session || !Number.isSafeInteger(body.session.store_version) || body.session.store_version<0 ||
              typeof body.session.snapshot_digest!=="string" || !/^sha256:[0-9a-f]{64}$/.test(body.session.snapshot_digest) ||
              (body.target!==null && (typeof body.target!=="string" || !/^[ABCDEM][0-9]{4}$/.test(body.target)))) fail("Invalid read-only nearby request.");
          const queryArgs=["session","source-hotseat-nearby","--save-dir",saveDir,"--contract",contract,"--scenario",args["--scenario"],"--mode",args["--mode"],"--viewer-side",body.side,"--preview-unit",body.unit,"--expected-version",String(body.session.store_version),"--preview-digest",body.session.snapshot_digest];
          if(body.target!==null)queryArgs.push("--preview-target",body.target);
          const result=await runFile(binary,queryArgs,{maxBuffer:MAX_OUTPUT_BYTES,windowsHide:true});
          const preview=JSON.parse(result.stdout);
          if(preview.viewer_side!==body.side||preview.unit_id!==body.unit||!sameHotseatBinding(preview.session_binding,body.session)||preview.execution_permitted!==false)fail("Nearby result binding differs.");
          return {preview};
        }
        if (path !== "/api/apply" || !exactKeys(body, ["side", "command"]) || !["axis", "cw"].includes(body.side)) fail("Unsupported local action.");
        const command = body.command;
        if (!command || typeof command !== "object" || command.actor !== body.side || !allowedOperations.has(command.operation) || !["cna-local-hotseat-command/v1", "cna-local-hotseat-command/v2", "cna-local-hotseat-command/v3", "cna-local-hotseat-command/v4", "cna-local-hotseat-command/v5", "cna-local-hotseat-command/v6"].includes(command.schema)) fail("Command does not match the explicit side handoff.");
        const viewArgs = ["session", "source-hotseat-view", "--save-dir", saveDir, "--contract", contract, "--scenario", args["--scenario"], "--mode", args["--mode"], "--viewer-side", body.side];
        const beforeResult = await runFile(binary, viewArgs, { maxBuffer: MAX_OUTPUT_BYTES, windowsHide: true });
        const beforeView = JSON.parse(beforeResult.stdout);
        if (beforeView.viewer_side !== body.side || !sameHotseatBinding(beforeView.session_binding, command.session)) {
          return { outcome: "rejected", error: "This command is stale or belongs to a different side/session. Reload the live view before choosing again.", view: beforeView };
        }
        const commandPath = join(temporary, `${randomBytes(16).toString("hex")}.json`);
        const file = await open(commandPath, "wx", 0o600);
        try {
          await file.writeFile(JSON.stringify(command), "utf8");
        } finally {
          await file.close();
        }
        const outcome = await applyAndRefresh({
          beforeView,
          command,
          apply: async () => {
            try {
              await runFile(binary, ["session", "source-hotseat-apply-command", "--save-dir", saveDir, "--contract", contract, "--scenario", args["--scenario"], "--mode", args["--mode"], "--command-file", commandPath], { maxBuffer: MAX_OUTPUT_BYTES, windowsHide: true });
            } catch (error) {
              const diagnostic = `${error?.stderr ?? ""}\n${error?.stdout ?? ""}`;
              error.authoritativeRejection = /(?:invalid input:|command rejected:)/.test(diagnostic);
              throw error;
            } finally {
              await rm(commandPath, { force: true });
            }
          },
          refresh: async () => {
            const refreshed = await runFile(binary, viewArgs, { maxBuffer: MAX_OUTPUT_BYTES, windowsHide: true });
            return JSON.parse(refreshed.stdout);
          },
        });
        return outcome;
      };
      const current = serial.then(task, task);
      serial = current.catch(() => {});
      try {
        const outcome = await current;
        const status = bridgeResponseStatus(path, outcome);
        json(response, status, outcome);
      } catch {
        json(response, 400, { outcome: "rejected", error: "The local request was rejected before the compiled apply step. Reload the live view before choosing again." });
      }
      return;
    }

    if (request.method !== "GET" && request.method !== "HEAD") return json(response, 405, { error: "Method not allowed." });
    let relative;
    try {
      relative = decodeURIComponent(path === "/" ? "/index.html" : path);
    } catch {
      return json(response, 400, { error: "Invalid path." });
    }
    if (relative.includes("\\") || relative.includes("\0") || relative.split("/").some((part) => part === "..")) return json(response, 400, { error: "Invalid path." });
    const filePath = resolve(clientRoot, `.${relative}`);
    if (!filePath.startsWith(clientRoot + sep)) return json(response, 404, { error: "Not found." });
    try {
      const servedPath = await realpath(filePath);
      if (!servedPath.startsWith(clientRoot + sep)) return json(response, 404, { error: "Not found." });
      const bytes = await readFile(servedPath);
      const type = ({ ".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8", ".css": "text/css; charset=utf-8", ".svg": "image/svg+xml", ".png": "image/png", ".ico": "image/x-icon" })[extname(servedPath)] ?? "application/octet-stream";
      const content = servedPath.endsWith("index.html")
        ? bytes.toString("utf8").replace("</head>", `<script nonce="${nonce}">window.__CNA_LOCAL_HOTSEAT__={nonce:"${nonce}"};</script></head>`)
        : bytes;
      send(response, 200, request.method === "HEAD" ? "" : content, type, {
        "Content-Security-Policy": `default-src 'none'; script-src 'self' 'nonce-${nonce}'; style-src 'self'; img-src 'self' data:; connect-src 'self'; font-src 'self'; base-uri 'none'; frame-ancestors 'none'; object-src 'none'`,
      });
    } catch {
      json(response, 404, { error: "Not found." });
    }
  });

  listener.on("error", async () => {
    await rm(temporary, { recursive: true, force: true });
    process.exitCode = 1;
  });
  listener.listen(0, "127.0.0.1", () => {
    const address = listener.address();
    if (!address || typeof address === "string") fail("Local listener did not bind to an IPv4 port.");
    expectedHost = `127.0.0.1:${address.port}`;
    origin = `http://${expectedHost}`;
    process.stdout.write(`${origin}\n`);
  });
  let expectedHost = "";
  let origin = "";
  const shutdown = async () => {
    listener.close();
    await rm(temporary, { recursive: true, force: true });
    process.exit(0);
  };
  process.once("SIGINT", shutdown);
  process.once("SIGTERM", shutdown);
}

main().catch(() => {
  process.stderr.write("Local hotseat bridge could not start. Check the supplied local paths and options.\n");
  process.exitCode = 1;
});
