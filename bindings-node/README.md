# VeriMath for Node.js

![VeriMath](https://raw.githubusercontent.com/hsreika/VeriMath/064c1aa88431ff47ac4a3c8897404c00d346fe49/brand/verimath-compact.svg)


Grade a mathematical answer from JavaScript or TypeScript. The package includes a WebAssembly build of the Rust engine and works with Node.js 22 or later.

```sh
npm install verimath
```

```js
import { verify } from "verimath";

const result = verify("1/2", "0.5");
console.log(result.equivalent); // true
```

A result of `false` means the answers differ. A result of `null` sends the answer to review. Inspect `status` and `message` for the reason. [Grading rules and examples](https://github.com/hsreika/VeriMath/blob/main/docs/node.md)
