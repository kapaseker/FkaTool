import http from "node:http";
import { createReadStream, existsSync } from "node:fs";
import { join } from "node:path";

import { watchPreview } from "./rebuild.mjs";

const web = new URL("./web/", import.meta.url);
const port = Number(process.env.FKA_PREVIEW_PORT ?? 18332);
if (process.platform !== "win32") throw new Error("The preview launcher requires Windows.");
if (!Number.isInteger(port) || port < 1 || port > 65535) throw new Error("Invalid FKA_PREVIEW_PORT.");

const fonts = join(process.env.SystemRoot ?? "C:\\Windows", "Fonts");
for (const name of ["msyh.ttc", "CascadiaMono.ttf"]) {
  if (!existsSync(join(fonts, name))) {
    throw new Error("Required Windows font is missing: " + join(fonts, name));
  }
}
const files = new Map([
  ["/", [new URL("index.html", web), "text/html; charset=utf-8"]],
  ["/plex.ttf", [new URL("plex.ttf", web), "font/ttf"]],
  ["/chinese.ttc", [join(fonts, "msyh.ttc"), "font/collection"]],
  ["/mono.ttf", [join(fonts, "CascadiaMono.ttf"), "font/ttf"]],
]);
const packageFiles = new Map([
  ["fkatool_preview.js", "text/javascript"],
  ["fkatool_preview_bg.wasm", "application/wasm"],
]);

let revision = null;
let buildStatus = "building";
let packageDirectory;
const server = http.createServer((request, response) => {
  const path = new URL(request.url, "http://127.0.0.1").pathname;
  response.setHeader("Cache-Control", "no-store");
  if (path === "/__preview") {
    response.setHeader("Content-Type", "application/json");
    response.end(JSON.stringify({ revision, buildStatus }));
    return;
  }

  let entry = files.get(path);
  if (packageDirectory && path.startsWith("/pkg/" + revision + "/")) {
    const name = path.split("/").at(-1);
    const mime = packageFiles.get(name);
    if (mime) entry = [new URL(name, packageDirectory), mime];
  }
  if (!entry || !existsSync(entry[0])) {
    response.writeHead(404).end();
    return;
  }
  response.setHeader("Content-Type", entry[1]);
  createReadStream(entry[0]).on("error", error => response.destroy(error)).pipe(response);
});

server.once("error", error => {
  console.error(error.message);
  process.exitCode = 1;
});
server.listen(port, "127.0.0.1", () => {
  console.log("FkaTool preview: http://127.0.0.1:" + port + "/");
  watchPreview(port, directory => {
    packageDirectory = directory;
    revision = Date.now().toString();
  }, status => { buildStatus = status; });
});
