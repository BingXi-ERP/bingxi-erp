import { spawn, spawnSync } from "node:child_process";
import {
  appendFileSync,
  existsSync,
  mkdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { join, resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import { stripVTControlCharacters } from "node:util";
import {
  freePort,
  killIdeProcess,
  killProcessTree as killIdeTree,
  resolveIdeExecutable,
  resolveProfile,
  startIde,
  waitForChildExit,
  waitForIdePort,
} from "./start-miniapp-automator.mjs";

const QR_PATTERN = /data:image\/(png|jpe?g);base64,([A-Za-z0-9+/=]+)/i;
const LOGIN_FAILURE_PATTERN = /login failed|二维码超时|QR_PATH_NOT_VALID/i;

function parseArgs(argv) {
  const [mode, ...rest] = argv;
  if (!["start", "wait", "cleanup", "run-login"].includes(mode ?? "")) {
    throw new Error("用法：start|wait|cleanup --cli <path> --results <dir>");
  }
  const options = { mode };
  for (let index = 0; index < rest.length; index += 1) {
    const argument = rest[index];
    if (
      ![
        "--cli",
        "--results",
        "--raw-log",
        "--timeout-ms",
        "--poll-ms",
      ].includes(argument)
    ) {
      throw new Error(`未知参数：${argument}`);
    }
    const value = rest[index + 1];
    if (value === undefined || value.startsWith("--")) {
      throw new Error(`缺少参数值：${argument}`);
    }
    options[argument.slice(2)] = value;
    index += 1;
  }
  return options;
}

function requiredOption(options, name) {
  const value = options[name];
  if (typeof value !== "string" || value.trim() === "") {
    throw new Error(`缺少必需参数：--${name}`);
  }
  return resolve(value);
}

function integerOption(options, name, fallback) {
  if (options[name] === undefined) return fallback;
  const value = Number(options[name]);
  if (!Number.isSafeInteger(value) || value <= 0) {
    throw new Error(`--${name} 必须是正整数`);
  }
  return value;
}

function quoteWindowsArgument(value) {
  if (/[\r\n"%]/.test(value)) throw new Error("CLI 参数包含不安全字符");
  return `"${value}"`;
}

function windowsCommandLine(cliPath, args) {
  return `"${[quoteWindowsArgument(cliPath), ...args.map(quoteWindowsArgument)].join(" ")}"`;
}

function spawnCli(cliPath, args, options = {}) {
  if (process.platform === "win32") {
    return spawn(
      "cmd.exe",
      ["/d", "/s", "/c", windowsCommandLine(cliPath, args)],
      {
        windowsHide: true,
        windowsVerbatimArguments: true,
        ...options,
      },
    );
  }
  return spawn(cliPath, args, { detached: true, ...options });
}

function isProcessRunning(pid) {
  if (!Number.isSafeInteger(pid) || pid <= 0) return false;
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    if (error?.code === "ESRCH") return false;
    throw error;
  }
}

function killProcessTree(pid) {
  if (!isProcessRunning(pid)) return;
  if (process.platform === "win32") {
    const result = spawnSync("taskkill", ["/pid", String(pid), "/t", "/f"], {
      stdio: "ignore",
    });
    if (result.status !== 0 && result.status !== 128) {
      throw new Error(`终止开发者工具登录进程失败：${result.status}`);
    }
    return;
  }
  try {
    process.kill(-pid, "SIGKILL");
  } catch (error) {
    if (error?.code !== "ESRCH") throw error;
  }
}

function extractQr(output) {
  const match = output.match(QR_PATTERN);
  if (!match) return null;
  return {
    extension: match[1].toLowerCase() === "png" ? "png" : "jpg",
    data: match[2],
  };
}

function sanitizeLoginOutput(output) {
  return stripVTControlCharacters(output)
    .replace(
      /data:image\/(?:png|jpe?g);base64,[A-Za-z0-9+/=]+/gi,
      "[redacted-qr]",
    )
    .trim();
}

function writeSanitizedLog(resultsDir, output) {
  writeFileSync(
    join(resultsDir, "devtools-login.log"),
    `${sanitizeLoginOutput(output)}\n`,
  );
}

function statePath(resultsDir) {
  return join(resultsDir, "devtools-login-state.json");
}

function rawLogPath(resultsDir) {
  return join(resultsDir, ".devtools-login-raw.log");
}

function qrPath(resultsDir, extension) {
  return join(resultsDir, `devtools-login-qr.${extension}`);
}

function readState(resultsDir) {
  const path = statePath(resultsDir);
  if (!existsSync(path)) throw new Error(`登录状态文件不存在：${path}`);
  const state = JSON.parse(readFileSync(path, "utf8"));
  if (
    !Number.isSafeInteger(state.pid) ||
    state.pid <= 0 ||
    typeof state.rawLogPath !== "string" ||
    typeof state.qrPath !== "string"
  ) {
    throw new Error(`登录状态文件非法：${path}`);
  }
  return state;
}

function removeLoginFiles(resultsDir) {
  rmSync(statePath(resultsDir), { force: true });
  rmSync(rawLogPath(resultsDir), { force: true });
  for (const extension of ["png", "jpg"]) {
    rmSync(qrPath(resultsDir, extension), { force: true });
  }
}

function cleanup(resultsDir) {
  killIdeProcess(resultsDir);
  if (existsSync(statePath(resultsDir))) {
    const state = readState(resultsDir);
    killProcessTree(state.pid);
    if (typeof state.userDirPath === "string") {
      rmSync(join(state.userDirPath, ".ide"), { force: true });
    }
  }
  removeLoginFiles(resultsDir);
}

function runLogin(cliPath, rawLogPathValue) {
  return new Promise((resolveRun, rejectRun) => {
    const child = spawnCli(cliPath, ["login", "-f", "base64"], {
      stdio: ["ignore", "pipe", "pipe"],
    });
    child.stdout.on("data", (chunk) => appendFileSync(rawLogPathValue, chunk));
    child.stderr.on("data", (chunk) => appendFileSync(rawLogPathValue, chunk));
    child.once("error", rejectRun);
    child.once("close", (code) => {
      if (code === 0) resolveRun();
      else rejectRun(new Error(`CLI login 退出码 ${code}`));
    });
  });
}

async function prepareProfile(cliPath, resultsDir, timeoutMs, pollMs) {
  const profile = await resolveProfile(cliPath, resultsDir, timeoutMs);
  mkdirSync(profile.userDirPath, { recursive: true });
  writeFileSync(join(profile.userDirPath, ".ide-status"), "On");
  rmSync(join(profile.userDirPath, ".ide"), { force: true });
  const ideExecutable = resolveIdeExecutable(
    profile.installPath,
    profile.appPath,
  );
  const idePort = await freePort();
  let remotePort = await freePort();
  while (remotePort === idePort) remotePort = await freePort();
  let ide = startIde(
    ideExecutable,
    idePort,
    remotePort,
    profile.userDirPath,
    resultsDir,
    "ide-process.log",
  );
  try {
    await waitForIdePort(
      join(profile.userDirPath, ".ide"),
      ide,
      resultsDir,
      5000,
      pollMs,
    );
  } catch {
    killIdeTree(ide);
    await waitForChildExit(ide, 5000);
    rmSync(join(resultsDir, "ide.pid"), { force: true });
    writeFileSync(join(profile.userDirPath, ".ide-status"), "On");
    ide = startIde(
      ideExecutable,
      idePort,
      remotePort,
      profile.userDirPath,
      resultsDir,
      "ide-process-retry.log",
    );
    await waitForIdePort(
      join(profile.userDirPath, ".ide"),
      ide,
      resultsDir,
      timeoutMs,
      pollMs,
    );
  }
  return profile.userDirPath;
}

async function start(cliPath, resultsDir, timeoutMs, pollMs) {
  cleanup(resultsDir);
  mkdirSync(resultsDir, { recursive: true });
  const userDirPath = await prepareProfile(
    cliPath,
    resultsDir,
    timeoutMs,
    pollMs,
  );
  const rawPath = rawLogPath(resultsDir);
  writeFileSync(rawPath, "");
  const child = spawn(
    process.execPath,
    [
      fileURLToPath(import.meta.url),
      "run-login",
      "--cli",
      cliPath,
      "--results",
      resultsDir,
      "--raw-log",
      rawPath,
    ],
    {
      cwd: resultsDir,
      detached: true,
      windowsHide: true,
      stdio: "ignore",
    },
  );
  child.once("error", (error) => {
    appendFileSync(rawPath, `spawn error: ${error.message}\n`);
  });
  child.unref();
  writeFileSync(
    statePath(resultsDir),
    `${JSON.stringify({ pid: child.pid, userDirPath, rawLogPath: rawPath, qrPath: "", startedAt: Date.now() })}\n`,
  );

  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    const output = readFileSync(rawPath, "utf8");
    const qr = extractQr(output);
    if (qr) {
      const target = qrPath(resultsDir, qr.extension);
      writeFileSync(target, Buffer.from(qr.data, "base64"));
      const state = readState(resultsDir);
      state.qrPath = target;
      writeFileSync(statePath(resultsDir), `${JSON.stringify(state)}\n`);
      writeSanitizedLog(resultsDir, output);
      console.log(`MINIAPP_DEVTOOLS_LOGIN_QR_READY path=${target}`);
      return;
    }
    if (!isProcessRunning(child.pid)) {
      writeSanitizedLog(resultsDir, output);
      cleanup(resultsDir);
      throw new Error(
        `开发者工具登录在生成二维码前退出：${sanitizeLoginOutput(output)}`,
      );
    }
    await sleep(pollMs);
  }
  const output = readFileSync(rawPath, "utf8");
  writeSanitizedLog(resultsDir, output);
  cleanup(resultsDir);
  throw new Error(
    `开发者工具登录二维码生成超时（${timeoutMs}ms）：${sanitizeLoginOutput(output)}`,
  );
}

function runCliCapture(cliPath, args, timeoutMs) {
  return new Promise((resolveRun, rejectRun) => {
    const child = spawnCli(cliPath, args, {
      stdio: ["ignore", "pipe", "pipe"],
    });
    let output = "";
    child.stdout.on("data", (chunk) => {
      output += chunk.toString();
    });
    child.stderr.on("data", (chunk) => {
      output += chunk.toString();
    });
    const timer = setTimeout(() => {
      killProcessTree(child.pid);
      rejectRun(new Error(`CLI ${args[0]} 超时（${timeoutMs}ms）`));
    }, timeoutMs);
    child.once("error", (error) => {
      clearTimeout(timer);
      rejectRun(error);
    });
    child.once("close", (code) => {
      clearTimeout(timer);
      if (code === 0) resolveRun(output);
      else rejectRun(new Error(`CLI ${args[0]} 退出码 ${code}`));
    });
  });
}

function parseIsLogin(output) {
  const match = output.match(/\{\s*"login"\s*:\s*(true|false)\s*\}/i);
  if (!match) throw new Error("无法解析 cli islogin 输出");
  return match[1].toLowerCase() === "true";
}

async function wait(cliPath, resultsDir, timeoutMs, pollMs) {
  const state = readState(resultsDir);
  const deadline = Date.now() + timeoutMs;
  while (isProcessRunning(state.pid)) {
    if (Date.now() >= deadline) {
      cleanup(resultsDir);
      throw new Error(`等待开发者工具扫码登录超时（${timeoutMs}ms）`);
    }
    await sleep(pollMs);
  }

  const output = readFileSync(state.rawLogPath, "utf8");
  writeSanitizedLog(resultsDir, output);
  if (LOGIN_FAILURE_PATTERN.test(output)) {
    cleanup(resultsDir);
    throw new Error(`开发者工具登录失败：${sanitizeLoginOutput(output)}`);
  }
  const isLoginOutput = await runCliCapture(cliPath, ["islogin"], timeoutMs);
  if (!parseIsLogin(isLoginOutput)) {
    cleanup(resultsDir);
    throw new Error("开发者工具未登录，不能继续 automator E2E");
  }
  cleanup(resultsDir);
  console.log("MINIAPP_DEVTOOLS_LOGIN_OK");
}

async function main() {
  const options = parseArgs(process.argv.slice(2));
  const resultsDir = requiredOption(options, "results");
  const timeoutMs = integerOption(options, "timeout-ms", 180000);
  const pollMs = integerOption(options, "poll-ms", 250);
  mkdirSync(resultsDir, { recursive: true });
  if (options.mode === "cleanup") {
    cleanup(resultsDir);
    return;
  }
  const cliPath = requiredOption(options, "cli");
  if (options.mode === "run-login") {
    const rawLog = requiredOption(options, "raw-log");
    await runLogin(cliPath, rawLog);
    return;
  }
  if (options.mode === "start") {
    await start(cliPath, resultsDir, timeoutMs, pollMs);
    return;
  }
  await wait(cliPath, resultsDir, timeoutMs, pollMs);
}

main().catch((error) => {
  console.error(`[miniapp-devtools-login] ${error.message}`);
  process.exitCode = 1;
});
