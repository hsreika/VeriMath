# VeriMath for Node.js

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
