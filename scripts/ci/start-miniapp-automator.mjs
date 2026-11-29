import { spawn, spawnSync } from "node:child_process";
import {
  appendFileSync,
  closeSync,
  existsSync,
  mkdirSync,
  openSync,
  readFileSync,
  renameSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { basename, dirname, isAbsolute, join, resolve } from "node:path";
import { createConnection, createServer } from "node:net";
import { setTimeout as sleep } from "node:timers/promises";
import { stripVTControlCharacters } from "node:util";
import { fileURLToPath } from "node:url";

const valueOptions = new Set([
  "--cli",
  "--ide-executable",
  "--project",
  "--results",
  "--auto-port",
  "--open-timeout-ms",
  "--ide-timeout-ms",
  "--ide-warmup-ms",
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

function freePort() {
  return new Promise((resolvePort, rejectPort) => {
    const server = createServer();
    server.once("error", rejectPort);
    server.listen(0, "127.0.0.1", () => {
      const address = server.address();
      if (!address || typeof address === "string") {
        server.close();
        rejectPort(new Error("无法分配空闲端口"));
        return;
      }
      server.close((error) =>
        error ? rejectPort(error) : resolvePort(address.port),
      );
    });
  });
}

function startIde(
  ideExecutable,
  idePort,
  remotePort,
  userDirPath,
  resultsDir,
  logName,
) {
  const logPath = join(resultsDir, logName);
  const logDescriptor = openSync(logPath, "w");
  const env = { ...process.env };
  delete env.ELECTRON_RUN_AS_NODE;
  // CLI 的 Electron 启动分支以 <profile>Default 为 cwd，避免 IDE 落到另一份用户数据。
  const ideCwd = `${dirname(userDirPath)}Default`;
  mkdirSync(ideCwd, { recursive: true });
  const args = [
    "--cli",
    "--remote-port",
    String(remotePort),
    "--enable-service-port",
    "--ide-http-port",
    String(idePort),
    "--disable-gpu",
  ];
  const spawnOptions = {
    cwd: ideCwd,
    detached: true,
    windowsHide: true,
    env,
    stdio: ["ignore", logDescriptor, logDescriptor],
  };
  const child =
    process.platform === "win32" && ideExecutable.toLowerCase().endsWith(".cmd")
      ? spawn(
          "cmd.exe",
          ["/d", "/s", "/c", windowsCommandLine(ideExecutable, args)],
          { ...spawnOptions, windowsVerbatimArguments: true },
        )
      : spawn(ideExecutable, args, spawnOptions);
  closeSync(logDescriptor);
  child.once("error", (error) => {
    appendFileSync(logPath, `spawn error: ${error.message}\n`);
  });
  child.unref();
  writeFileSync(join(resultsDir, "ide.pid"), `${child.pid}\n`);
  return child;
}

function killIdeProcess(resultsDir) {
  const pidPath = join(resultsDir, "ide.pid");
  if (!existsSync(pidPath)) return;
  const pid = Number(readFileSync(pidPath, "utf8").trim());
  if (!Number.isSafeInteger(pid) || pid <= 0) {
    throw new Error(`IDE PID 文件非法：${pidPath}`);
  }
  if (process.platform === "win32") {
    const result = spawnSync("taskkill", ["/pid", String(pid), "/t", "/f"], {
      stdio: "ignore",
    });
    if (result.status !== 0 && result.status !== 128) {
      throw new Error(`终止 IDE 进程失败，PID ${pid}，退出码 ${result.status}`);
    }
  } else {
    try {
      process.kill(-pid, "SIGKILL");
    } catch (error) {
      if (error.code !== "ESRCH") throw error;
    }
  }
  rmSync(pidPath, { force: true });
}

async function waitForChildExit(child, timeoutMs) {
  if (child.exitCode !== null || child.signalCode !== null) return;
  await new Promise((resolveExit) => {
    const timer = setTimeout(() => {
      child.off("exit", onExit);
      resolveExit();
    }, timeoutMs);
    const onExit = () => {
      clearTimeout(timer);
      resolveExit();
    };
    child.once("exit", onExit);
  });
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
        const output = stripVTControlCharacters(readFileSync(logPath, "utf8"));
        if (output.includes("initialize error:")) {
          finish(
            rejectRun,
            new Error(`CLI ${args[0]} 报告初始化失败，日志：${logPath}`),
          );
        } else {
          finish(resolveRun, output);
        }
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
  const installPath = output
    .match(/\[info\]\s+installPath\s+(.+)$/m)?.[1]
    ?.trim();
  const appPath = output.match(/\[info\]\s+appPath\s+(.+)$/m)?.[1]?.trim();
  const userDirPath = match?.[1]?.trim();
  if (
    !userDirPath ||
    !isAbsolute(userDirPath) ||
    basename(userDirPath) !== "Default" ||
    !installPath ||
    !isAbsolute(installPath) ||
    !appPath
  ) {
    throw new Error("无法从 CLI 调试输出解析 userDirPath/installPath/appPath");
  }
  const profileId = basename(dirname(userDirPath));
  if (!/^[0-9a-f]{32}$/.test(profileId))
    throw new Error("CLI 返回的 profile ID 不合法");
  return { userDirPath, profileId, installPath, appPath };
}

function resolveIdeExecutable(installPath, appPath) {
  const candidates = isAbsolute(appPath)
    ? [appPath]
    : [
        resolve(installPath, appPath),
        resolve(dirname(installPath), appPath),
        resolve(dirname(dirname(installPath)), appPath),
      ];
  const executable = candidates.find(
    (candidate) => existsSync(candidate) && statSync(candidate).isFile(),
  );
  if (!executable) {
    throw new Error(
      `无法从 CLI installPath/appPath 定位 IDE：${candidates.join(", ")}`,
    );
  }
  return executable;
}

async function openProject(idePort, project, resultsDir, timeoutMs) {
  const logPath = join(resultsDir, "ide-open.log");
  const query = new URLSearchParams({ project });
  const url = `http://127.0.0.1:${idePort}/v2/open?${query.toString()}`;
  appendFileSync(logPath, `request=${url}\n`);
  let response;
  try {
    response = await fetch(url, {
      signal: AbortSignal.timeout(timeoutMs),
    });
  } catch (error) {
    if (error instanceof Error && error.name === "TimeoutError") {
      appendFileSync(logPath, `status=timeout\n${error.message}\n`);
      throw new Error(
        `IDE open 请求超时（${timeoutMs}ms）：${url}，日志：${logPath}`,
      );
    }
    appendFileSync(logPath, `status=error\n${error.message}\n`);
    throw new Error(
      `IDE open 请求失败：${error.message}；${url}，日志：${logPath}`,
    );
  }
  const body = await response.text();
  appendFileSync(logPath, `status=${response.status}\n${body}\n`);
  if (response.status !== 200) {
    throw new Error(
      `IDE open 请求失败：HTTP ${response.status}，日志：${logPath}`,
    );
  }
}

async function waitForIdePort(
  idePortFile,
  child,
  resultsDir,
  timeoutMs,
  pollMs,
) {
  const deadline = Date.now() + timeoutMs;
  let lastError = new Error("尚未读取到端口");
  while (Date.now() < deadline) {
    if (child.exitCode !== null || child.signalCode !== null) {
      throw new Error(
        `IDE 进程提前退出，退出码 ${child.exitCode ?? child.signalCode}，日志：${join(resultsDir, "ide-process.log")}`,
      );
    }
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

async function waitForPortsClosed(ports, timeoutMs, pollMs) {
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
    if (openPorts.length === 0 && unresolvedPorts.length === 0) {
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
  let quitError;
  try {
    await runCli(
      cliPath,
      ["quit"],
      resultsDir,
      Math.max(1, Math.floor(timeoutMs / 2)),
      "devtools-quit.log",
    );
  } catch (error) {
    quitError = error;
  }
  killIdeProcess(resultsDir);
  if (quitError) throw quitError;
  if (state) {
    const remainingMs = timeoutMs - (Date.now() - startedAt);
    if (remainingMs <= 0) throw new Error("IDE/automator 清理超时");
    await waitForPortsClosed([state.idePort, state.autoPort], remainingMs, 100);
    rmSync(join(state.userDirPath, ".ide"), { force: true });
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

  const { userDirPath, profileId, installPath, appPath } = await resolveProfile(
    cliPath,
    resultsDir,
    openTimeoutMs,
  );
  mkdirSync(userDirPath, { recursive: true });
  const idePortFile = join(userDirPath, ".ide");
  rmSync(idePortFile, { force: true });
  writeFileSync(join(userDirPath, ".ide-status"), "On");

  const ideExecutable = options["ide-executable"]
    ? requiredOption(options, "ide-executable")
    : resolveIdeExecutable(installPath, appPath);
  if (!existsSync(ideExecutable)) {
    throw new Error(`未找到微信开发者工具 IDE：${ideExecutable}`);
  }
  const ideWarmupMs = integerOption(options, "ide-warmup-ms", 5000);
  const idePort = await freePort();
  let remotePort = await freePort();
  while (remotePort === idePort) remotePort = await freePort();
  let ide = startIde(
    ideExecutable,
    idePort,
    remotePort,
    userDirPath,
    resultsDir,
    "ide-process.log",
  );
  let actualIdePort;
  try {
    actualIdePort = await waitForIdePort(
      idePortFile,
      ide,
      resultsDir,
      ideWarmupMs,
      pollMs,
    );
  } catch {
    killProcessTree(ide);
    await waitForChildExit(ide, 5000);
    rmSync(join(resultsDir, "ide.pid"), { force: true });
    writeFileSync(join(userDirPath, ".ide-status"), "On");
    ide = startIde(
      ideExecutable,
      idePort,
      remotePort,
      userDirPath,
      resultsDir,
      "ide-process-retry.log",
    );
    actualIdePort = await waitForIdePort(
      idePortFile,
      ide,
      resultsDir,
      ideTimeoutMs,
      pollMs,
    );
  }
  const statePath = join(resultsDir, "ide-state.json");
  writeIdeState(statePath, { idePort: actualIdePort, autoPort, userDirPath });

  await openProject(actualIdePort, project, resultsDir, openTimeoutMs);

  const autoStartedAt = Date.now();
  const autoOutput = await runCli(
    cliPath,
    ["auto", "--project", project, "--auto-port", String(autoPort)],
    resultsDir,
    autoTimeoutMs,
    "automator.log",
  );
  const actualAutoPort = parseAutoPort(autoOutput);
  writeIdeState(statePath, {
    idePort: actualIdePort,
    autoPort: actualAutoPort,
    userDirPath,
  });
  const remainingMs = autoTimeoutMs - (Date.now() - autoStartedAt);
  if (remainingMs <= 0) throw new Error("cli auto 调用超时");
  await waitForPort(actualAutoPort, remainingMs, pollMs, "automator");
  console.log(
    `MINIAPP_AUTOMATOR_READY autoPort=${actualAutoPort} idePort=${actualIdePort} profile=${profileId}`,
  );
}

export {
  freePort,
  killIdeProcess,
  killProcessTree,
  resolveIdeExecutable,
  resolveProfile,
  startIde,
  waitForChildExit,
  waitForIdePort,
};

if (
  process.argv[1] !== undefined &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  main().catch((error) => {
    console.error(`[miniapp-automator] ${error.message}`);
    process.exitCode = 1;
  });
}
