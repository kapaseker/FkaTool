import { execFile, spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, watch } from "node:fs";
import { mkdir, readFile, rm, stat } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";

const preview = new URL("./", import.meta.url);
const workspace = new URL("../../", preview);
const target = new URL("target/preview/", workspace);
const wasmTarget = "wasm32-unknown-unknown";
const bindgenVersion = "0.2.130";
const archiveName = "wasm-bindgen-" + bindgenVersion + "-x86_64-pc-windows-msvc";
const archiveHash = "844d23f1b56097549b936dd2e0d561fadebc1e8c9e985d5068b6b919654104ad";
const execute = promisify(execFile);

function run(program, args, env = process.env) {
  return new Promise((resolve, reject) => {
    const child = spawn(program, args, {
      cwd: fileURLToPath(workspace), env, stdio: "inherit", windowsHide: true,
    });
    child.once("error", reject);
    child.once("close", (code, signal) => {
      if (code === 0) resolve();
      else reject(new Error(program + " exited with " + (signal ?? code)));
    });
  });
}

async function hasBindgenVersion(path) {
  try {
    const result = await execute(path, ["--version"], { windowsHide: true });
    return result.stdout.trim() === "wasm-bindgen " + bindgenVersion;
  } catch {
    return false;
  }
}

async function prepareToolchain() {
  const { stdout } = await execute("rustup", ["target", "list", "--installed"], {
    cwd: fileURLToPath(workspace), windowsHide: true,
  });
  if (!stdout.split(/\r?\n/).includes(wasmTarget)) {
    await run("rustup", ["target", "add", wasmTarget]);
  }
  if (await hasBindgenVersion("wasm-bindgen")) return "wasm-bindgen";

  const executable = fileURLToPath(new URL(archiveName + "/wasm-bindgen.exe", target));
  if (existsSync(executable) && await hasBindgenVersion(executable)) return executable;

  await mkdir(target, { recursive: true });
  const archive = new URL(archiveName + ".tar.gz", target);
  const path = fileURLToPath(archive);
  const url = "https://github.com/wasm-bindgen/wasm-bindgen/releases/download/" +
    bindgenVersion + "/" + archiveName + ".tar.gz";
  console.log("Downloading wasm-bindgen " + bindgenVersion + "...");
  try {
    await run("curl.exe", ["--fail", "--silent", "--show-error", "--location", "--retry", "2",
      "--connect-timeout", "15", "--max-time", "120", "--output", path, url]);
    const hash = createHash("sha256").update(await readFile(archive)).digest("hex");
    if (hash !== archiveHash) throw new Error("wasm-bindgen archive SHA-256 mismatch.");
    await run("tar.exe", ["-xzf", path, "-C", fileURLToPath(target)]);
  } finally {
    await rm(archive, { force: true });
  }
  if (!await hasBindgenVersion(executable)) throw new Error("wasm-bindgen version mismatch.");
  return executable;
}

export function watchPreview(port, publish, onBuild) {
  let bindgen;
  let timeout;
  let building = false;
  let pending = false;
  let slot = 0;
  let publishedMtime;

  function schedule() {
    clearTimeout(timeout);
    timeout = setTimeout(rebuild, 200);
  }

  async function rebuild() {
    if (building) {
      pending = true;
      return;
    }
    building = true;
    onBuild("building");
    console.log("Building GPUI preview...");
    try {
      bindgen ??= await prepareToolchain();
      const out = new URL("bindgen-" + port + "-" + slot + "/", target);
      const wasm = new URL(wasmTarget + "/debug/fkatool_preview.wasm", target);
      await run("cargo", [
        "rustc", "--locked", "--manifest-path", fileURLToPath(new URL("Cargo.toml", preview)),
        "--target-dir", fileURLToPath(target), "--target", wasmTarget, "--lib",
        "--", "-C", "link-arg=-z", "-C", "link-arg=stack-size=8388608",
      ], { ...process.env, RUSTC_BOOTSTRAP: "wasm_thread" });
      const { mtimeNs } = await stat(wasm, { bigint: true });
      if (mtimeNs !== publishedMtime) {
        await mkdir(out, { recursive: true });
        await run(bindgen, ["--target", "web", "--out-dir", fileURLToPath(out), fileURLToPath(wasm)]);
        publish(out);
        publishedMtime = mtimeNs;
        slot = 1 - slot;
        console.log("GPUI preview updated.");
      }
      onBuild("ready");
    } catch (error) {
      onBuild("failed");
      console.error(error.message);
    } finally {
      building = false;
      if (pending) {
        pending = false;
        schedule();
      }
    }
  }

  for (const folder of ["src/", "assets/image/", "ue/preview/src/"]) {
    watch(new URL(folder, workspace), { recursive: true }, schedule);
  }
  watch(preview, (_, name) => {
    if (name === "Cargo.toml" || name === "Cargo.lock" || name === "build.rs") schedule();
  });
  schedule();
}
