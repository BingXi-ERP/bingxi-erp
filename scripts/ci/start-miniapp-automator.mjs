import { spawn, spawnSync } from "node:child_process";
import {
  closeSync,
  existsSync,
  mkdirSync,
  openSync,
  readFileSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { basename, dirname, isAbsolute, join, resolve } from "node:path";
import { createConnection } from "node:net";
import { setTimeout as sleep } from "node:timers/promises";
import { stripVTControlCharacters } from "node:util";

const valueOptions = new Set([
  "--cli",
  "--project",
  "--results",
  "--auto-port",
  "--open-timeout-ms",
  "--ide-timeout-ms",
  "--auto-timeout-ms",
  "--cleanup-timeout-ms",
  "--poll-ms",
]);

function parseArgs(argv) {
  const options = { cleanup: false };
  for (let index = 0; index < argv.length; index += 1) {
    const argument = argv[index];
    if (argument === "--cleanup") {
      options.cleanup = true;
      continue;
    }
    if (!valueOptions.has(argument)) throw new Error(`未知参数：${argument}`);
    const value = argv[index + 1];
    if (value === undefined || value.startsWith("--"))
      throw new Error(`缺少参数值：${argument}`);
    options[argument.slice(2)] = value;
    index += 1;
  }
  return options;
}

function requiredOption(options, name) {
  const value = options[name];
  if (typeof value !== "string" || value.trim() === "")
    throw new Error(`缺少必需参数：--${name}`);
  return resolve(value);
}

function integerOption(options, name, fallback) {
  if (options[name] === undefined) return fallback;
  const value = Number(options[name]);
  if (!Number.isSafeInteger(value) || value <= 0)
    throw new Error(`--${name} 必须是正整数`);
  return value;
}

function quoteWindowsArgument(value) {
  if (/[\r\n"%]/.test(value)) throw new Error("CLI 参数包含不安全字符");
  return `"${value}"`;
}

function windowsCommandLine(cliPath, args) {
  return `"${[quoteWindowsArgument(cliPath), ...args.map(quoteWindowsArgument)].join(" ")}"`;
}

function spawnCli(cliPath, args, stdio = "pipe") {
  if (process.platform === "win32") {
    return spawn(
      "cmd.exe",
      ["/d", "/s", "/c", windowsCommandLine(cliPath, args)],
      {
        windowsHide: true,
        windowsVerbatimArguments: true,
        stdio,
      },
    );
  }
  return spawn(cliPath, args, { detached: true, stdio });
}

function killProcessTree(child) {
  if (!child.pid || child.exitCode !== null || child.signalCode !== null)
    return;
  if (process.platform === "win32") {
    spawnSync("taskkill", ["/pid", String(child.pid), "/t", "/f"], {
      stdio: "ignore",
    });
    return;
  }
  try {
    process.kill(-child.pid, "SIGKILL");
  } catch (error) {
    if (error.code !== "ESRCH") throw error;
  }
}

async function runCli(cliPath, args, resultsDir, timeoutMs, logName) {
  const logPath = join(resultsDir, logName);
  const logDescriptor = openSync(logPath, "w");
  const child = spawnCli(cliPath, args, [
    "ignore",
    logDescriptor,
    logDescriptor,
  ]);

  return new Promise((resolveRun, rejectRun) => {
    let settled = false;
    const finish = (callback, value) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      callback(value);
    };
    const timer = setTimeout(() => {
      killProcessTree(child);
      finish(
        rejectRun,
        new Error(`CLI ${args[0]} 超时（${timeoutMs}ms），日志：${logPath}`),
      );
    }, timeoutMs);
    child.once("error", (error) => finish(rejectRun, error));
    child.once("exit", (code, signal) => {
      closeSync(logDescriptor);
      if (code === 0) {
        finish(
          resolveRun,
          stripVTControlCharacters(readFileSync(logPath, "utf8")),
        );
      } else {
        finish(
          rejectRun,
          new Error(
            `CLI ${args[0]} 退出码 ${code ?? signal}，日志：${logPath}`,
          ),
        );
      }
    });
  });
}

function connectPort(port, timeoutMs) {
  return new Promise((resolveConnect, rejectConnect) => {
    const socket = createConnection({ host: "127.0.0.1", port });
    const timer = setTimeout(() => {
      socket.destroy();
      rejectConnect(new Error("连接超时"));
    }, timeoutMs);
    socket.once("connect", () => {
      clearTimeout(timer);
      socket.destroy();
      resolveConnect();
    });
    socket.once("error", (error) => {
      clearTimeout(timer);
      socket.destroy();
      rejectConnect(error);
    });
  });
}

async function resolveProfile(cliPath, resultsDir, timeoutMs) {
  const output = await runCli(
    cliPath,
    ["--lang", "en", "--debug"],
    resultsDir,
    timeoutMs,
    "devtools-debug.log",
  );
  const match = output.match(/\[info\]\s+userDirPath\s+(.+)$/m);
  const userDirPath = match?.[1]?.trim();
  if (
    !userDirPath ||
    !isAbsolute(userDirPath) ||
    basename(userDirPath) !== "Default"
  ) {
    throw new Error("无法从 CLI 调试输出解析 userDirPath");
  }
  const profileId = basename(dirname(userDirPath));
  if (!/^[0-9a-f]{32}$/.test(profileId))
    throw new Error("CLI 返回的 profile ID 不合法");
  return { userDirPath, profileId };
}

async function waitForIdePort(idePortFile, timeoutMs, pollMs) {
  const deadline = Date.now() + timeoutMs;
  let lastError = new Error("尚未读取到端口");
  while (Date.now() < deadline) {
    try {
      const content = readFileSync(idePortFile, "utf8").trim();
      if (!/^\d+$/.test(content)) {
        throw new Error(`IDE 端口文件内容非法：${idePortFile}`);
      }
      const port = Number(content);
      if (port < 1 || port > 65535) {
        throw new Error(`IDE 端口超出范围：${port}`);
      }
      try {
        await connectPort(port, Math.min(500, pollMs * 4));
        return port;
      } catch (error) {
        lastError = error;
      }
    } catch (error) {
      if (error.code !== "ENOENT") lastError = error;
    }
    await sleep(pollMs);
  }
  throw new Error(
    `IDE 端口文件未就绪或端口连接失败：${idePortFile}；${lastError.message}`,
  );
}

function parseAutoPort(output) {
  const match = output.match(/"autoPort"\s*:\s*(\d+)/);
  const port = Number(match?.[1]);
  if (!Number.isSafeInteger(port) || port < 1 || port > 65535) {
    throw new Error("无法从 cli auto 输出解析 autoPort");
  }
  return port;
}

async function waitForPort(port, timeoutMs, pollMs, label) {
  const deadline = Date.now() + timeoutMs;
  let lastError = new Error("尚未连接");
  while (Date.now() < deadline) {
    try {
      await connectPort(port, Math.min(500, pollMs * 4));
      return;
    } catch (error) {
      lastError = error;
    }
    await sleep(pollMs);
  }
  throw new Error(
    `${label} 未在 ${timeoutMs}ms 内监听 ${port}；${lastError.message}`,
  );
}

function writeIdeState(statePath, state) {
  const temporaryPath = `${statePath}.${process.pid}.tmp`;
  writeFileSync(temporaryPath, `${JSON.stringify(state)}\n`);
  renameSync(temporaryPath, statePath);
}

async function waitForPortsClosed(ports, idePortFile, timeoutMs, pollMs) {
  const deadline = Date.now() + timeoutMs;
  let lastError = new Error("尚未确认关闭");
  while (Date.now() < deadline) {
    const openPorts = [];
    const unresolvedPorts = [];
    for (const port of ports) {
      try {
        await connectPort(port, Math.min(500, pollMs * 4));
        openPorts.push(port);
      } catch (error) {
        if (error.code === "ECONNREFUSED") continue;
        unresolvedPorts.push({ port, error });
      }
    }
    if (
      openPorts.length === 0 &&
      unresolvedPorts.length === 0 &&
      !existsSync(idePortFile)
    ) {
      return;
    }
    lastError = new Error(
      [
        openPorts.length > 0 ? `端口仍可连接：${openPorts.join(",")}` : "",
        unresolvedPorts.length > 0
          ? `端口关闭状态未确认：${unresolvedPorts
              .map(
                ({ port, error }) => `${port}(${error.code ?? error.message})`,
              )
              .join(",")}`
          : "",
        existsSync(idePortFile) ? "IDE 端口文件仍存在" : "",
      ]
        .filter(Boolean)
        .join("；"),
    );
    await sleep(pollMs);
  }
  throw new Error(`IDE/automator 清理未完成：${lastError.message}`);
}

async function cleanup(cliPath, resultsDir, timeoutMs) {
  const statePath = join(resultsDir, "ide-state.json");
  const state = existsSync(statePath)
    ? JSON.parse(readFileSync(statePath, "utf8"))
    : null;
  if (
    state &&
    (typeof state.idePort !== "number" ||
      !Number.isSafeInteger(state.idePort) ||
      state.idePort < 1 ||
      state.idePort > 65535 ||
      typeof state.autoPort !== "number" ||
      !Number.isSafeInteger(state.autoPort) ||
      state.autoPort < 1 ||
      state.autoPort > 65535 ||
      typeof state.userDirPath !== "string" ||
      basename(state.userDirPath) !== "Default")
  ) {
    throw new Error(`清理状态文件非法：${statePath}`);
  }

  const startedAt = Date.now();
  await runCli(
    cliPath,
    ["quit"],
    resultsDir,
    Math.max(1, Math.floor(timeoutMs / 2)),
    "devtools-quit.log",
  );
  if (state) {
    const remainingMs = timeoutMs - (Date.now() - startedAt);
    if (remainingMs <= 0) throw new Error("IDE/automator 清理超时");
    await waitForPortsClosed(
      [state.idePort, state.autoPort],
      join(state.userDirPath, ".ide"),
      remainingMs,
      100,
    );
    rmSync(statePath, { force: true });
  }
}

async function main() {
  const options = parseArgs(process.argv.slice(2));
  const cliPath = requiredOption(options, "cli");
  const resultsDir = requiredOption(options, "results");
  mkdirSync(resultsDir, { recursive: true });

  if (options.cleanup) {
    await cleanup(
      cliPath,
      resultsDir,
      integerOption(options, "cleanup-timeout-ms", 10000),
    );
    return;
  }

  const project = requiredOption(options, "project");
  const autoPort = integerOption(options, "auto-port", 9420);
  if (autoPort > 65535) throw new Error("--auto-port 不能超过 65535");
  const openTimeoutMs = integerOption(options, "open-timeout-ms", 90000);
  const ideTimeoutMs = integerOption(options, "ide-timeout-ms", 90000);
  const autoTimeoutMs = integerOption(options, "auto-timeout-ms", 90000);
  const pollMs = integerOption(options, "poll-ms", 250);

  const { userDirPath, profileId } = await resolveProfile(
    cliPath,
    resultsDir,
    openTimeoutMs,
  );
  mkdirSync(userDirPath, { recursive: true });
  const idePortFile = join(userDirPath, ".ide");
  rmSync(idePortFile, { force: true });
  writeFileSync(join(userDirPath, ".ide-status"), "On");

  await runCli(
    cliPath,
    ["open", "--project", project],
    resultsDir,
    openTimeoutMs,
    "ide-open.log",
  );
  const idePort = await waitForIdePort(idePortFile, ideTimeoutMs, pollMs);
  const statePath = join(resultsDir, "ide-state.json");
  writeIdeState(statePath, { idePort, autoPort, userDirPath });

  const autoStartedAt = Date.now();
  const autoOutput = await runCli(
    cliPath,
    ["auto", "--project", project, "--auto-port", String(autoPort)],
    resultsDir,
    autoTimeoutMs,
    "automator.log",
  );
  const actualAutoPort = parseAutoPort(autoOutput);
  writeIdeState(statePath, { idePort, autoPort: actualAutoPort, userDirPath });
  const remainingMs = autoTimeoutMs - (Date.now() - autoStartedAt);
  if (remainingMs <= 0) throw new Error("cli auto 调用超时");
  await waitForPort(actualAutoPort, remainingMs, pollMs, "automator");
  console.log(
    `MINIAPP_AUTOMATOR_READY autoPort=${actualAutoPort} idePort=${idePort} profile=${profileId}`,
  );
}

main().catch((error) => {
  console.error(`[miniapp-automator] ${error.message}`);
  process.exitCode = 1;
});
