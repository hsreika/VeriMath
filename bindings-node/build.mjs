import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));
const args = process.argv.slice(2);
if (args.length > 1 || (args.length === 1 && args[0] !== "--browser")) {
    throw new Error("Usage: node bindings-node/build.mjs [--browser]");
}
const browser = args[0] === "--browser";
const directory = browser ? "dist/browser" : "dist/node";
const output = new URL(`../${directory}/`, import.meta.url);
const target = "wasm32-unknown-unknown";
const run = (command, args) => execFileSync(command, args, { cwd: root, stdio: "inherit" });

run("cargo", ["build", "--locked", "--release", "--target-dir", "target", "--target", target, "-p", "verimath-node"]);
mkdirSync(output, { recursive: true });
run("wasm-bindgen", ["--target", browser ? "web" : "nodejs", "--out-dir", directory, "--out-name", "verimath",
    `target/${target}/release/verimath_node.wasm`]);
for (const name of ["LICENSE", "THIRD-PARTY-NOTICES.txt"]) {
    copyFileSync(new URL(`../${name}`, import.meta.url), new URL(name, output));
}
if (browser) {
    const read = name => readFileSync(new URL(name, output), "utf8");
    const notices = [read("LICENSE"), read("THIRD-PARTY-NOTICES.txt")].join("\n\n")
        .replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
    const wasm = readFileSync(new URL("verimath_bg.wasm", output)).toString("base64");
    const glue = read("verimath.js");
    if (/<\/script/i.test(glue)) throw new Error("Generated module contains an HTML script end tag");
    const template = readFileSync(new URL("./checker.html", import.meta.url), "utf8");
    const wordmark = theme => readFileSync(new URL("../brand/verimath-wordmark-" + theme + ".svg", import.meta.url))
        .toString("base64");
    const page = template.replace("__WORDMARK_LIGHT__", () => wordmark("light"))
        .replace("__WORDMARK_DARK__", () => wordmark("dark")).replace("/*__VERIMATH_MODULE__*/", () => glue)
        .replace("__WASM_BASE64__", () => wasm).replace("__LICENSE_TEXT__", () => notices);
    writeFileSync(new URL("../verimath-checker.html", output), page);
} else {
    const manifest = JSON.parse(readFileSync(new URL("./package.json", import.meta.url), "utf8"));
    delete manifest.private;
    writeFileSync(new URL("package.json", output), JSON.stringify(manifest, null, 2) + "\n");
    copyFileSync(new URL("./README.md", import.meta.url), new URL("README.md", output));
}
