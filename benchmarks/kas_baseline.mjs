// Run the published KAS API on the same ordered pairs as the Python benchmark.
import {readFileSync} from "node:fs";
import {createRequire} from "node:module";
import {resolve} from "node:path";
import {pathToFileURL} from "node:url";

const require = createRequire(resolve(process.argv[2], "package.json"));
const entry = require.resolve("@khanacademy/kas");
const KAS = await import(pathToFileURL(entry));
const rows = JSON.parse(readFileSync(0, "utf8"));
const options = {functions: ["f", "g", "h"]};
function sweep() {
    return rows.map(([key, actual]) => {
        const a = KAS.parse(actual, options);
        const b = KAS.parse(key, options);
        if (!a.parsed || !b.parsed) return null;
        return KAS.compare(a.expr, b.expr, {form: false}).equal;
    });
}

const first = sweep();
const samples = [];
const changed = new Set();
for (let i = 0; i < 51; i++) {
    const start = process.hrtime.bigint();
    const observed = sweep();
    samples.push(Number(process.hrtime.bigint() - start));
    observed.forEach((result, row) => {
        if (result !== first[row]) changed.add(row);
    });
}
process.stdout.write(JSON.stringify({node: process.version, kas: KAS.libVersion,
    outcomes: first, varying_rows: [...changed], samples_ns: samples}));
