import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));
const output = new URL("../dist/node/", import.meta.url);
const target = "wasm32-unknown-unknown";
const run = (command, args) => execFileSync(command, args, { cwd: root, stdio: "inherit" });

run("cargo", ["build", "--locked", "--release", "--target-dir", "target", "--target", target, "-p", "verimath-node"]);
mkdirSync(output, { recursive: true });
run("wasm-bindgen", ["--target", "nodejs", "--out-dir", "dist/node", "--out-name", "verimath",
    `target/${target}/release/verimath_node.wasm`]);
for (const [source, name] of [
    ["./package.json", "package.json"], ["../LICENSE", "LICENSE"],
    ["../THIRD-PARTY-NOTICES.txt", "THIRD-PARTY-NOTICES.txt"],
]) {
    copyFileSync(new URL(source, import.meta.url), new URL(name, output));
}
